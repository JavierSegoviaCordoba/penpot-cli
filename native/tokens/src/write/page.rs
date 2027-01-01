// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The page while it is written. Penpot keeps every change for the end, so some of its functions see the layers as they were.

use std::collections::HashSet;

use penpot_sync_engine::apply::resize_parents;
use penpot_sync_engine::cljs::Uuid;
use penpot_sync_engine::geom::Tree;
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::refused::Result;
use penpot_sync_engine::value::Shape;

use super::Written;
use super::guides::{self, Guide};

pub struct Page<'a> {
    /// The layers of the page that is open in Penpot.
    pub current: &'a Objects,
    /// The layers before anything was written.
    pub before: Objects,
    pub objects: &'a mut Objects,
    guides: Vec<Guide>,
    written: Written,
    seen: HashSet<Uuid>,
}

impl<'a> Page<'a> {
    pub fn new(current: &'a Objects, objects: &'a mut Objects) -> Self {
        Self {
            current,
            before: objects.snapshot(),
            objects,
            guides: Vec::new(),
            written: Written::default(),
            seen: HashSet::new(),
        }
    }

    /// `update-shapes`. `change` says whether the layer is not as it was.
    pub fn edit(&mut self, ids: &[Uuid], change: impl Fn(&mut Shape) -> Result<bool>) -> Result<()> {
        for id in ids {
            let Some(shape) = self.objects.get(*id) else { continue };
            let mut shape = shape.as_ref().clone();
            if change(&mut shape)? {
                self.objects.set(*id, shape);
                self.mark(*id);
            }
        }
        Ok(())
    }

    /// The same, and then the groups above are measured, also when nothing changed.
    pub fn edit_and_measure(&mut self, ids: &[Uuid], change: impl Fn(&mut Shape) -> Result<bool>) -> Result<()> {
        self.edit(ids, change)?;
        self.measure(ids)
    }

    /// `apply-modifiers`. `after` gets each layer as it was, and as it is once it has moved.
    pub fn apply(&mut self, tree: &Tree, after: impl Fn(&Shape, &mut Shape) -> Result<()>) -> Result<()> {
        let moved: Vec<Uuid> = tree.keys().copied().filter(|id| *id != Uuid::ZERO).collect();
        guides::follow(&mut self.guides, &self.before, tree)?;
        self.edit(&moved, |shape| {
            let before = shape.clone();
            tree[&shape.id()].apply(shape)?;
            after(&before, shape)?;
            Ok(before.attributes() != shape.attributes())
        })?;
        self.measure(&moved)
    }

    /// Penpot looks for the guides in the page that is open, so the ones of another page stay.
    pub fn follow_guides(&mut self, guides: &[Guide]) {
        self.guides = guides.iter().filter(|guide| guide.is_in(self.current)).cloned().collect();
    }

    pub fn measure(&mut self, ids: &[Uuid]) -> Result<()> {
        let groups = resize_parents(self.objects, ids)?;
        groups.into_iter().for_each(|id| self.mark(id));
        Ok(())
    }

    fn mark(&mut self, id: Uuid) {
        if self.seen.insert(id) {
            self.written.changed.push(id);
        }
    }

    pub fn lay_out_later(&mut self, ids: &[Uuid]) {
        self.written.boards.extend(ids);
    }

    pub fn measure_later(&mut self, ids: &[Uuid]) {
        self.written.texts.extend(ids);
    }

    pub fn finish(mut self) -> Written {
        self.written.guides = guides::moved(&self.guides);
        for ids in [&mut self.written.boards, &mut self.written.texts] {
            let mut seen = HashSet::new();
            ids.retain(|id| seen.insert(*id));
        }
        self.written
    }
}
