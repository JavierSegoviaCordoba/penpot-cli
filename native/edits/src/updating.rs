// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.
//! Attributes that somebody writes in some layers: `update-shapes`, with what it asks for after it.

use anyhow::{Context, Result, bail};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::component::has_layout;
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::value::Shape;

use crate::commit::By;
use crate::marked::{Way, mark};
use crate::session::Session;
use crate::watch::Watch;

/// Whether what changes in a copy is something that somebody chose there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touches {
    Yes,
    No,
}

impl<W: Watch> Session<'_, W> {
    /// Changes layers of the open page. `change` gets each one, and the page with the ones that it changed before.
    pub(crate) fn update(&mut self, ids: &[Uuid], sides: &[Keyword], change: impl FnMut(&mut Shape, &Objects) -> Result<()>) -> Result<()> {
        self.update_as(Touches::Yes, ids, sides, change)
    }

    pub(crate) fn update_as(
        &mut self,
        touches: Touches,
        ids: &[Uuid],
        sides: &[Keyword],
        mut change: impl FnMut(&mut Shape, &Objects) -> Result<()>,
    ) -> Result<()> {
        let group = self.history.new_group();
        let page = self.open.page;
        let mut hidden = Vec::new();
        self.commit(By::Edit, group, |session| {
            let objects = &mut session.open.pages[page].objects;
            let before = objects.clone();
            for id in ids {
                let layer = objects.get(*id).context("the layer is not there")?.clone();
                let mut after = layer.as_ref().clone();
                change(&mut after, objects)?;
                if *layer == after {
                    continue;
                }
                if has_layout(&layer, kw::GRID) {
                    bail!("a change in a board with a grid is not done yet");
                }
                if layer.get(kw::HIDDEN) != after.get(kw::HIDDEN) {
                    hidden.push(*id);
                }
                if layer.kind() == Some(kw::TEXT) {
                    session.open.texts.insert(*id);
                }
                objects.set(*id, after);
            }
            if touches == Touches::Yes {
                mark(&before, objects, ids, Way { sides, still: None })?;
            }
            session.open.stage.update(&session.open.pages[page].objects)
        })?;
        self.lay_out_later(None, hidden);
        Ok(())
    }
}
