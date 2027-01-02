// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The changes of a swap, and the layers as they are after the ones that were applied: what `app.common.files.changes-builder` does without its undo.

use crate::apply::apply;
use crate::cljs::Uuid;
use crate::model::{Action, Container, ContainerId, Objects};
use crate::refused::Result;
use crate::sync::Changes;
use crate::value::Shape;

pub struct Steps {
    page: ContainerId,
    pub objects: Objects,
    actions: Vec<Action>,
    applied: usize,
}

impl Steps {
    pub fn new(page: &Container) -> Self {
        Self {
            page: page.id,
            objects: page.objects.clone(),
            actions: Vec::new(),
            applied: 0,
        }
    }

    /// `with-objects`: every change is applied again, now over these ones.
    pub fn restart(&mut self, objects: Objects) {
        self.objects = objects;
        self.applied = 0;
    }

    pub fn push(&mut self, action: Action) {
        self.actions.push(action);
    }

    /// `apply-changes-local`
    pub fn apply(&mut self) -> Result<()> {
        for action in &self.actions[self.applied..] {
            apply(&mut self.objects, action)?;
        }
        self.applied = self.actions.len();
        Ok(())
    }

    pub fn does(&mut self, action: Action) -> Result<()> {
        self.push(action);
        self.apply()
    }

    /// `concat-changes`: nobody sees these ones until the next time that something is applied.
    pub fn concat(&mut self, changes: Changes) {
        self.actions.extend(changes.into_lists().0.into_iter().map(|change| change.action));
    }

    /// The same, for the changes of somebody that came first. Its layers are the ones that count.
    pub fn concat_steps(&mut self, other: Self) {
        self.actions.extend(other.actions);
    }

    /// The page as it is now.
    pub fn container(&mut self) -> Container {
        Container {
            id: self.page,
            objects: self.objects.snapshot(),
        }
    }

    /// `update-shapes`
    pub fn update(&mut self, ids: &[Uuid], ignore_touched: bool, change: impl FnMut(&mut Shape) -> Result<()>) -> Result<()> {
        let mut changes = Changes::new(&self.container());
        changes.update(ids, ignore_touched, change)?;
        self.concat(changes);
        self.apply()
    }

    pub fn into_actions(self) -> Vec<Action> {
        self.actions
    }
}
