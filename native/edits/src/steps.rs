// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A step of a job, with what the program looks at after it, and the end of the job.

use std::sync::Arc;

use anyhow::{Context, Result, bail};
use penpot_checks::keep::own_places::moved;
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::component::in_copy;
use penpot_sync_engine::model::{Container, ContainerId, Objects};
use penpot_sync_engine::value::Value;
use rustc_hash::FxHashSet;

use crate::operation::Operation;
use crate::session::Session;
use crate::watch::Watch;

impl<W: Watch> Session<'_, W> {
    pub fn step(&mut self, operations: &[Operation]) -> Result<()> {
        let before: Vec<Objects> = self.open.pages.iter().map(|page| page.objects.clone()).collect();
        for (number, operation) in operations.iter().enumerate() {
            self.run(operation).with_context(|| format!("operation {}", number + 1))?;
        }
        self.end()?;
        self.check_kept(&before, operations)
    }

    /// `keep-own-places!` and `keep-tokens!`, when they have something to do, and it is refused here.
    fn check_kept(&self, before: &[Objects], operations: &[Operation]) -> Result<()> {
        let id = |id: &String| self.names.get(id).copied().or_else(|| Uuid::parse(id));
        let asked: FxHashSet<Uuid> = operations.iter().flat_map(Operation::layers).filter_map(id).collect();
        let design = self.open.design()?;
        for (was, page) in before.iter().zip(&self.open.pages) {
            if !moved(was, &page.objects, &design, &asked).is_empty() {
                bail!("a piece of a copy moves in its board, and to put it back is not done yet");
            }
            if loses_a_token(was, &page.objects) {
                bail!("a layer loses a token that nobody took off, and to put it back is not done yet");
            }
        }
        Ok(())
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

/// The layers of a copy follow the ones of their main, and lose what these lose.
fn loses_a_token(before: &Objects, after: &Objects) -> bool {
    let key = Keyword::new("applied-tokens");
    let mut layers = after.ids().filter_map(|id| Some((before.get(id)?, after.get(id)?)));
    layers.any(|(was, is)| {
        if Arc::ptr_eq(was, is) || in_copy(is) {
            return false;
        }
        let (was, is) = (was.get(key), is.get(key));
        let mut names = was.as_map().into_iter().flat_map(|names| names.iter());
        names.any(|(attribute, _)| is.as_map().is_none_or(|is| is.get(attribute.clone()).is_nil()))
    })
}
