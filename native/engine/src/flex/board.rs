// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `set-modifiers-layout` and `set-flex-layout-modifiers` of `app.common.geom.modifiers`: what the layers of a board move and grow.

use super::bounds_map::BoundsMap;
use super::child::place;
use super::layout::Board;
use super::lines::{Child, Line, lines};
use super::points::{Sides, pad};
use super::reflow::is_invalid;
use super::settle::settle;
use super::spacing::space;
use crate::cljs::{Uuid, kw};
use crate::component::{has_any_layout, has_layout, is_absolute};
use crate::geom::{Bounds, Tree, add_modifiers, in_parent, set_children_modifiers, transform_bounds};
use crate::model::Objects;
use crate::refused::{Refused, Result};
use crate::value::Shape;

/// `propagate-modifiers-layouts`: each layer after the one where it is.
pub fn lay_out_all(tree: &mut Tree, objects: &Objects, map: &BoundsMap, ids: &[Uuid]) -> Result<()> {
    ids.iter()
        .filter_map(|id| objects.get(*id))
        .try_for_each(|parent| lay_out_inside(tree, objects, map, parent))
}

/// `set-modifiers-layout`.
fn lay_out_inside(tree: &mut Tree, objects: &Objects, map: &BoundsMap, parent: &Shape) -> Result<()> {
    if has_layout(parent, kw::GRID) {
        return Err(Refused::new("a board with a grid follows its parent, and grids are not worked out"));
    }
    let absolute = |id: &Uuid| objects.get(*id).is_some_and(|shape| is_absolute(shape));
    let (free, placed): (Vec<Uuid>, Vec<Uuid>) = parent.children().iter().partition(|id| !has_any_layout(parent) || absolute(id));
    let modifiers = tree.get(&parent.id()).cloned().unwrap_or_default();
    set_children_modifiers(tree, objects, parent, &free, &|shape| map.get(shape.id()))?;
    if !has_any_layout(parent) {
        return Ok(());
    }
    let bounds = transform_bounds(&map.get(parent.id())?, &modifiers);
    let map = map.transform_only(tree, placed.iter().copied());
    let mut children = Vec::new();
    for child in placed.iter().filter_map(|id| objects.get(*id)).filter(|child| !is_invalid(child)) {
        children.push(Child::new(child, &in_parent(&map.get(child.id())?, &bounds))?);
    }
    flex(tree, parent, &bounds, children)
}

/// The loop of `set-flex-layout-modifiers`.
fn flex(tree: &mut Tree, parent: &Shape, bounds: &Bounds, children: Vec<Child>) -> Result<()> {
    let board = Board::of(parent)?;
    let inside = Sides::of(&pad(bounds, board.paddings));
    for mut line in layout_lines(&board, &inside, children, false)? {
        for at in 0..line.children.len() {
            let modifiers = place(&board, bounds, &inside, &mut line, at)?;
            add_modifiers(tree, line.children[at].shape.id(), &modifiers);
        }
    }
    Ok(())
}

/// `calc-layout-data`: the lines of a board with everything that the place of each layer needs. `inside` is without the paddings.
pub fn layout_lines(board: &Board, inside: &Sides, mut children: Vec<Child>, auto: bool) -> Result<Vec<Line>> {
    if !board.reverse {
        children.reverse();
    }
    let mut lines = lines(board, inside, children, auto);
    settle(board, inside, auto, &mut lines)?;
    for line in &mut lines {
        space(board, inside, auto, line);
        line.share(board)?;
    }
    Ok(lines)
}
