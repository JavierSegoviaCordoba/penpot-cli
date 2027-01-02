// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The layers of a page while they change, with the texts whose lines are not written yet. Nothing here says that a layer was touched.

use std::sync::Arc;

use anyhow::Result;
use penpot_renderer::page::Page;
use penpot_sync_engine::apply::{resize_parents, settle_grids, writes_order};
use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::geom::{Tree, apply_transform};
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::value::{Matrix, Shape};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::guides::Guides;

pub struct Layers<'a> {
    pub objects: &'a mut Objects,
    /// The texts that changed and whose lines have to be measured.
    pub texts: &'a mut FxHashSet<Uuid>,
    /// Whether something changed.
    pub changed: &'a mut bool,
    pub guides: &'a mut Guides,
    /// Whether the ones of a board go with it.
    pub guides_follow: bool,
}

impl Layers<'_> {
    /// `update-shapes`: only what is not equal counts.
    pub fn put(&mut self, layer: Shape) {
        self.change(layer);
    }

    /// The same, and it says whether the layer is another one.
    fn change(&mut self, layer: Shape) -> bool {
        let Some(before) = self.objects.get(layer.id()) else {
            return false;
        };
        if **before == layer {
            return false;
        }
        if layer.kind() == Some(kw::TEXT) {
            self.texts.insert(layer.id());
        }
        *self.changed = true;
        self.objects.set(layer.id(), layer);
        true
    }

    /// Each layer with its transform, and then the groups of all of them, unless nothing changed: then Penpot does not look at them.
    pub fn move_each(&mut self, moved: impl IntoIterator<Item = (Uuid, Matrix)>, ids: &[Uuid]) -> Result<()> {
        let mut changes = writes_order(self.objects, ids);
        for (id, matrix) in moved {
            let Some(layer) = self.objects.get(id) else {
                continue;
            };
            let mut layer = layer.as_ref().clone();
            apply_transform(&mut layer, &matrix)?;
            changes |= self.change(layer);
        }
        if !changes {
            return Ok(());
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
        self.move_with_guides(moved.into_iter().collect(), &ids)?;
        self.settle_grids(&ids)
    }

    fn move_with_guides(&mut self, moved: Vec<(Uuid, Matrix)>, ids: &[Uuid]) -> Result<()> {
        let boards: Vec<Arc<Shape>> = match self.guides_follow && !self.guides.is_empty() {
            true => moved.iter().filter_map(|(id, _)| self.objects.get(*id).cloned()).collect(),
            false => Vec::new(),
        };
        self.move_each(moved, ids)?;
        for before in boards {
            if let Some(after) = self.objects.get(before.id()) {
                self.guides.follow(&before, after);
            }
        }
        *self.changed |= self.guides.moved();
        Ok(())
    }
}

impl Page for Layers<'_> {
    fn objects(&self) -> &Objects {
        self.objects
    }

    fn transform(&mut self, asked: &[Uuid], moved: &[(Uuid, Matrix)]) -> Result<()> {
        let ids: Vec<Uuid> = asked.iter().copied().chain(moved.iter().map(|(id, _)| *id)).collect();
        self.move_with_guides(moved.to_vec(), &ids)
    }

    fn settle_grids(&mut self, ids: &[Uuid]) -> Result<()> {
        *self.changed |= settle_grids(self.objects, ids)?;
        Ok(())
    }

    fn replace(&mut self, layers: Vec<Shape>) -> Result<()> {
        layers.into_iter().for_each(|layer| self.put(layer));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use penpot_sync_engine::cljs::Keyword;
    use penpot_sync_engine::transit;
    use penpot_sync_engine::value::{Point, Pool, Value};

    use super::*;

    const PAGE: &str = r#"["^ ","~:guides",["^ ","~u00000000-0000-0000-0000-000000000003",["^ ","~:id","~u00000000-0000-0000-0000-000000000003",
        "~:axis","~:y","~:position",30,"~:frame-id","~u00000000-0000-0000-0000-000000000001"]],"~:board",["~#shape",["^ ",
        "~:id","~u00000000-0000-0000-0000-000000000001","~:type","~:frame","~:x",0,"~:y",20,"~:width",10,"~:height",10,
        "~:selrect",["~#rect",["^ ","~:x",0,"~:y",20,"~:width",10,"~:height",10,"~:x1",0,"~:y1",20,"~:x2",10,"~:y2",30]],
        "~:points",[["~#point",["^ ","~:x",0,"~:y",20]],["~#point",["^ ","~:x",10,"~:y",20]],["~#point",["^ ","~:x",10,"~:y",30]],
        ["~#point",["^ ","~:x",0,"~:y",30]]]]]]"#;

    #[test]
    fn what_the_layout_moves_takes_its_guides_with_it() {
        let page = transit::read(PAGE, &mut Pool::default()).unwrap();
        let Value::Shape(board) = page.get(Keyword::new("board")) else {
            panic!("a board")
        };
        let (mut objects, mut guides, id) = (Objects::default(), Guides::of(&page).unwrap(), board.id());
        objects.set(id, board);
        let (mut texts, mut changed) = (FxHashSet::default(), false);
        let mut layers = Layers {
            objects: &mut objects,
            texts: &mut texts,
            changed: &mut changed,
            guides: &mut guides,
            guides_follow: true,
        };
        let moved = [(id, Matrix::translation(Point::new(3.0, 7.0)))];
        layers.transform(&[id], &moved).unwrap();
        // As Penpot in a page that is not open.
        layers.guides_follow = false;
        layers.transform(&[id], &moved).unwrap();
        let now = guides.now(&page);
        assert_eq!(now[0].1.get(Keyword::new("position")).as_number(), Some(37.0));
        assert!(changed);
    }
}
