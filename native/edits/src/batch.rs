// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Changes of layers and of components that go in one commit: `app.common.files.changes-builder` with `update-shapes` and `update-component`.

use std::sync::Arc;

use anyhow::{Context, Result};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::model::{Action, Change, Container};
use penpot_sync_engine::sync::Changes;
use penpot_sync_engine::value::{Shape, Value};

use crate::commit::By;
use crate::properties::key;
use crate::session::Session;
use crate::watch::Watch;

/// What a component has that marks it as changed when it is another one: `mod-component`.
const MARKS: [&str; 5] = ["name", "path", "main-instance-id", "main-instance-page", "objects"];

pub struct Batch {
    changes: Changes,
    /// As each one is after the changes, the last time that it changed.
    components: Vec<Value>,
}

impl Batch {
    /// `update-shapes`
    pub fn layers(&mut self, ids: &[Uuid], mut change: impl FnMut(&mut Shape)) -> Result<()> {
        self.changes.update(ids, false, |layer| {
            change(layer);
            Ok(())
        })?;
        Ok(())
    }

    /// Any change of layers, applied.
    pub fn add(&mut self, action: Action) -> Result<()> {
        self.changes.redo(action);
        Ok(self.changes.apply()?)
    }

    /// Any change of the engine.
    pub fn changes(&mut self) -> &mut Changes {
        &mut self.changes
    }

    /// `add-component` or `update-component`.
    pub fn component(&mut self, component: Value) {
        let id = component.get(kw::ID);
        self.components.retain(|known| known.get(kw::ID) != id);
        self.components.push(component);
    }

    /// The component as the batch leaves it.
    pub fn latest(&self, component: &Value) -> Value {
        let id = component.get(kw::ID).as_uuid();
        id.and_then(|id| self.changed(id)).unwrap_or(component).clone()
    }

    /// The component as it is after what the batch has, when it changed it.
    pub fn changed(&self, id: Uuid) -> Option<&Value> {
        self.components.iter().find(|known| known.get(kw::ID).as_uuid() == Some(id))
    }
}

fn is_marked(before: &Value, after: &Value) -> bool {
    MARKS.iter().any(|name| before.get(key(name)) != after.get(key(name)))
}

impl<W: Watch> Session<'_, W> {
    /// Nothing yet, in the page that is open.
    pub(crate) fn batch(&self) -> Batch {
        Batch {
            changes: Changes::new(&Container {
                id: self.here(),
                objects: self.open.now().clone(),
            }),
            components: Vec::new(),
        }
    }

    /// Everything in one commit. The time of a component is written at the end.
    pub(crate) fn commit_batch(&mut self, batch: Batch) -> Result<()> {
        let Batch { changes, components } = batch;
        let file = self.open.files.get_mut(&self.open.id).context("the file is not there")?;
        let file = Arc::make_mut(file);
        let known = file.data(kw::COMPONENTS);
        for component in &components {
            let id = component.get(kw::ID).as_uuid().context("a component has no id")?;
            let before = known.as_map().map(|known| known.get(id).clone()).unwrap_or_default();
            if is_marked(&before, component) {
                self.touched.insert(id);
            }
            file.change_component(component)?;
        }
        let changes: Vec<Change> = changes.into_lists().0;
        let group = self.history.new_group();
        self.commit_changes(By::Edit, group, &changes)
    }

    /// The board where the variants are, of a component that is one of them.
    pub(crate) fn board_of_variants(component: &Value) -> Option<Uuid> {
        component.get(Keyword::new("variant-id")).as_uuid()
    }
}
