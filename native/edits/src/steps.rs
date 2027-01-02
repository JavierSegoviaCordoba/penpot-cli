// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A step of a job, with what the program looks at after it, and the end of the job.

use std::sync::Arc;

use anyhow::{Context, Result};
use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::model::{Container, ContainerId, Objects};
use penpot_sync_engine::value::Value;
use rustc_hash::FxHashSet;

use crate::operation::Operation;
use crate::session::Session;
use crate::watch::Watch;

impl<W: Watch> Session<'_, W> {
    pub fn step(&mut self, operations: &[Operation]) -> Result<()> {
        let layers = |session: &Self| -> Vec<Objects> { session.open.pages.iter().map(|page| page.objects.clone()).collect() };
        let before = layers(self);
        let mut wanted = Vec::new();
        for (number, operation) in operations.iter().enumerate() {
            let was = layers(self);
            let done = self.run(operation).and_then(|()| self.give_back(&was, operation));
            done.and_then(|()| self.still_asked(&mut wanted, operation))
                .with_context(|| format!("operation {}{}", number + 1, self.label(operation)))?;
        }
        let id = |id: &String| self.names.get(id).copied().or_else(|| Uuid::parse(id));
        let asked: FxHashSet<Uuid> = operations.iter().flat_map(Operation::layers).filter_map(id).collect();
        self.keep_tokens(&wanted)?;
        self.keep_own_places(&before, &asked)?;
        self.end()
    }

    /// What a person needs to find the layer of an operation that cannot be done.
    fn label(&self, operation: &Operation) -> String {
        let layers = operation.layers();
        let Some(said) = layers.first() else { return String::new() };
        let id = self.names.get(*said).copied().or_else(|| Uuid::parse(said));
        let mut pages = self.open.pages.iter();
        let layer = id.and_then(|id| pages.find_map(|page| page.objects.get(id)));
        let name = layer.and_then(|layer| layer.get(kw::NAME).as_text().map(str::to_owned));
        name.map_or_else(|| format!(", {said}"), |name| format!(", layer \"{name}\" ({said})"))
    }

    /// Opens every page that changed, as the program does at the end, and marks the components. `now`: in milliseconds.
    pub fn finish(&mut self, now: i64) -> Result<Value> {
        for page in 0..self.open.pages.len() {
            if self.open.pages[page].changed {
                self.go_to(page)?;
            }
        }
        self.end()?;
        let touched: Vec<Uuid> = self.touched.iter().copied().collect();
        let file = self.open.files.get_mut(&self.open.id).context("the file is not there")?;
        let file = Arc::make_mut(file);
        let old = |container: &&Container| matches!(container.id, ContainerId::Component(id) if self.old_components.contains(&id));
        let old: Vec<Container> = file.containers().filter(old).cloned().collect();
        let data = file.with_objects(&old, &touched, now);
        if let Value::Map(all) = &mut file.value {
            Arc::make_mut(all).set(kw::DATA, data);
        }
        self.open.value()
    }
}
