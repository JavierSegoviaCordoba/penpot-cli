// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Which layers the page changes at once, in its order: the components of a commit go in the order of its layers.

use anyhow::Result;
use penpot_renderer::page::Page;
use penpot_sync_engine::cljs::Uuid;
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::value::{Matrix, Shape};
use penpot_update::layers::Layers;

/// The layers of a page, with a note of the ones that were asked to move.
pub struct Noted<'a> {
    pub layers: Layers<'a>,
    pub order: &'a mut Vec<Uuid>,
}

impl Page for Noted<'_> {
    fn objects(&self) -> &Objects {
        self.layers.objects()
    }

    fn transform(&mut self, asked: &[Uuid], moved: &[(Uuid, Matrix)]) -> Result<()> {
        let ids = asked.iter().copied().chain(moved.iter().map(|(id, _)| *id));
        for id in ids.filter(|id| *id != Uuid::ZERO) {
            if !self.order.contains(&id) {
                self.order.push(id);
            }
        }
        self.layers.transform(asked, moved)
    }

    fn settle_grids(&mut self, ids: &[Uuid]) -> Result<()> {
        self.layers.settle_grids(ids)
    }

    fn replace(&mut self, layers: Vec<Shape>) -> Result<()> {
        self.layers.replace(layers)
    }
}
