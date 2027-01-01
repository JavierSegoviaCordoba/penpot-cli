// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The layers of a page while they change, with the texts whose lines are not written yet. Nothing here says that a layer was touched.

use anyhow::Result;
use penpot_renderer::page::Page;
use penpot_sync_engine::apply::resize_parents;
use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::geom::{Tree, apply_transform};
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::value::{Matrix, Shape};
use rustc_hash::{FxHashMap, FxHashSet};

pub struct Layers<'a> {
    pub objects: &'a mut Objects,
    /// The texts that changed and whose lines have to be measured.
    pub texts: &'a mut FxHashSet<Uuid>,
    /// Whether something changed.
    pub changed: &'a mut bool,
}

impl Layers<'_> {
    /// `update-shapes`: only what is not equal counts.
    pub fn put(&mut self, layer: Shape) {
        let Some(before) = self.objects.get(layer.id()) else {
            return;
        };
        if **before == layer {
            return;
        }
        if layer.kind() == Some(kw::TEXT) {
            self.texts.insert(layer.id());
        }
        *self.changed = true;
        self.objects.set(layer.id(), layer);
    }

    /// Each layer with its transform, and then the groups of all of them.
    pub fn move_each(&mut self, moved: impl IntoIterator<Item = (Uuid, Matrix)>, ids: &[Uuid]) -> Result<()> {
        for (id, matrix) in moved {
            let Some(layer) = self.objects.get(id) else {
                continue;
            };
            let mut layer = layer.as_ref().clone();
            apply_transform(&mut layer, &matrix)?;
            self.put(layer);
        }
        let groups = resize_parents(self.objects, ids)?;
        *self.changed |= !groups.is_empty();
        Ok(())
    }

    /// `apply-modifiers`, in a page that is not open. `asked` were laid out again, also the ones that do not move.
    pub fn follow(&mut self, asked: &[Uuid], tree: &Tree) -> Result<()> {
        let mut moved: FxHashMap<Uuid, Matrix> = asked.iter().map(|id| (*id, Matrix::UNIT)).collect();
        moved.extend(tree.iter().map(|(id, modifiers)| (*id, modifiers.matrix())));
        moved.remove(&Uuid::ZERO);
        let ids: Vec<Uuid> = moved.keys().copied().collect();
        self.move_each(moved, &ids)
    }
}

impl Page for Layers<'_> {
    fn objects(&self) -> &Objects {
        self.objects
    }

    fn transform(&mut self, asked: &[Uuid], moved: &[(Uuid, Matrix)]) -> Result<()> {
        let ids: Vec<Uuid> = asked.iter().copied().chain(moved.iter().map(|(id, _)| *id)).collect();
        self.move_each(moved.iter().copied(), &ids)
    }

    fn replace(&mut self, layers: Vec<Shape>) -> Result<()> {
        layers.into_iter().for_each(|layer| self.put(layer));
        Ok(())
    }
}
