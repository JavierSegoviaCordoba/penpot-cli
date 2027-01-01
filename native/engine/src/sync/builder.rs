// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The list of changes as they are made, with the layers as they are after them: `app.common.files.changes-builder`.

use std::collections::VecDeque;
use std::sync::Arc;

use crate::apply::apply;
use crate::cljs::{Keyword, Uuid, kw};
use crate::model::{Action, Change, Container, ContainerId, Objects, Operation};
use crate::refused::Result;
use crate::value::Shape;

/// Changes of one container. The ones of a `concat` are not applied until the next time that something is.
#[derive(Debug)]
pub struct Changes {
    container: ContainerId,
    objects: Objects,
    redo: Vec<Change>,
    /// The last thing that was done is the first one.
    undo: VecDeque<Change>,
    applied: usize,
}

impl Changes {
    /// `empty-changes` with a container and its layers.
    pub fn new(container: &Container) -> Self {
        Self {
            container: container.id,
            objects: container.objects.clone(),
            redo: Vec::new(),
            undo: VecDeque::new(),
            applied: 0,
        }
    }

    fn change(&self, action: Action) -> Change {
        Change {
            container: self.container,
            action,
        }
    }

    pub fn redo(&mut self, action: Action) {
        let change = self.change(action);
        self.redo.push(change);
    }

    pub fn undo(&mut self, action: Action) {
        let change = self.change(action);
        self.undo.push_front(change);
    }

    /// `apply-changes-local`.
    pub fn apply(&mut self) -> Result<()> {
        for change in &self.redo[self.applied..] {
            apply(&mut self.objects, &change.action)?;
        }
        self.applied = self.redo.len();
        Ok(())
    }

    /// The container with its layers as they are now.
    pub fn container(&mut self) -> Container {
        Container {
            id: self.container,
            objects: self.objects.snapshot(),
        }
    }

    /// `concat-changes`: the other ones go after these, without being applied.
    pub fn concat(&mut self, other: Self) {
        self.redo.extend(other.redo);
        for change in other.undo.into_iter().rev() {
            self.undo.push_front(change);
        }
    }

    pub fn into_lists(self) -> (Vec<Change>, VecDeque<Change>) {
        (self.redo, self.undo)
    }

    /// `update-shapes`: whatever a function changes in some layers.
    pub fn update(&mut self, ids: &[Uuid], ignore_touched: bool, mut change: impl FnMut(&mut Shape) -> Result<()>) -> Result<()> {
        for id in ids {
            let Some(before) = self.objects.get(*id).cloned() else { continue };
            let mut after = before.as_ref().clone();
            change(&mut after)?;
            self.difference(*id, &before, &after, ignore_touched);
        }
        self.apply()
    }

    fn difference(&mut self, id: Uuid, before: &Arc<Shape>, after: &Shape, ignore_touched: bool) {
        let mut redo = Vec::new();
        let mut undo = vec![Operation::SetTouched(before.get(kw::TOUCHED))];
        for attribute in different(before, after) {
            redo.push(Operation::Set {
                attribute,
                value: after.get(attribute),
                ignore_touched: Some(ignore_touched),
                ignore_geometry: Some(false),
            });
            undo.push(Operation::untouched(attribute, before.get(attribute)));
        }
        if !redo.is_empty() {
            undo[1..].reverse();
            self.redo(Action::Modify { id, operations: redo });
            self.undo(Action::Modify { id, operations: undo });
        }
    }
}

/// The attributes that two layers do not have equal.
fn different(before: &Shape, after: &Shape) -> Vec<Keyword> {
    let mut attributes: Vec<Keyword> = [before, after]
        .iter()
        .flat_map(|shape| shape.attributes())
        .map(|(attribute, _)| attribute)
        .collect();
    attributes.sort_unstable();
    attributes.dedup();
    attributes.retain(|attribute| before.get(*attribute) != after.get(*attribute));
    attributes
}
