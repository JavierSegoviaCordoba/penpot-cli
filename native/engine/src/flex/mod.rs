// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The layout of the layers inside of a piece that follows its parent: what `set-objects-modifiers` of `app.common.geom.modifiers` does
//! after the constraints. The flex layout is in this folder and the one of the grids in `grid`.

mod auto;
mod board;
mod bounds_map;
mod child;
mod content;
mod grid;
mod layout;
mod least_size;
mod line_start;
mod lines;
mod points;
mod reflow;
mod relayout;
mod settle;
mod share;
mod spacing;

use crate::cljs::{Uuid, kw};
use crate::geom::Tree;
use crate::model::Objects;
use crate::model::tree::is_kind;
use crate::refused::Result;

use auto::{find_auto, merge, size_auto};
use board::lay_out_all;
use bounds_map::BoundsMap;
use reflow::resolve_tree;
pub use relayout::{follow, reflow};

/// `objects` has only the piece and what is inside of it. `tree` comes with the constraints already in it.
pub fn lay_out(tree: &mut Tree, objects: &Objects, piece: Uuid) -> Result<()> {
    if !is_laid_out(tree, objects, piece) {
        return Ok(());
    }
    let ids = resolve_tree(objects, piece);
    let map = BoundsMap::new(objects).transform(tree);
    let mut moved = Tree::default();
    lay_out_all(&mut moved, objects, &map, &ids)?;
    merge(tree, &moved);
    size_auto(tree, &find_auto(objects, &ids), objects, map.transform(&moved))
}

/// `filter-layouts-ids` for one layer, whose modifiers the constraints do not change: a board of the page that only moves keeps everything.
fn is_laid_out(tree: &Tree, objects: &Objects, piece: Uuid) -> bool {
    let on_page = objects
        .get(piece)
        .is_some_and(|shape| is_kind(shape, kw::FRAME) && shape.frame_id() == Some(Uuid::ZERO));
    tree.get(&piece)
        .is_some_and(|modifiers| !modifiers.is_empty() && !(on_page && modifiers.only_moves()))
}
