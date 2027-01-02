// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The boards that take the size of what they have inside: `sizing-auto-modifiers` of `app.common.geom.modifiers` and what it uses.

use std::sync::Arc;

use rustc_hash::FxHashSet;

use super::board::lay_out_all;
use super::bounds_map::BoundsMap;
use super::content::content_bounds;
use super::grid;
use super::layout::{Place, Sizing, has_sizing, height_sizing, justify, width_sizing};
use super::points::Sides;
use super::reflow::{children_of, resolve_subtree, resolve_tree};
use crate::cljs::{Uuid, kw};
use crate::component::{has_any_layout, has_layout, is_absolute};
use crate::geom::{Modifiers, Resize, Tree, add_modifiers};
use crate::model::Objects;
use crate::model::tree::parent_ids;
use crate::refused::Result;
use crate::value::{Point, Shape};

/// Whether the board has to be measured again. Inside of a grid also when it fills its cell.
fn adapts(objects: &Objects, shape: &Shape, sizing: impl Fn(Sizing) -> bool) -> bool {
    let in_grid = || {
        shape
            .parent_id()
            .and_then(|parent| objects.get(parent))
            .is_some_and(|parent| has_layout(parent, kw::GRID))
    };
    sizing(Sizing::Auto) || (sizing(Sizing::Fill) && in_grid())
}

/// `find-auto-layouts`.
pub fn find_auto(objects: &Objects, ids: &[Uuid]) -> Vec<Uuid> {
    let is_auto = |id: &Uuid| {
        objects
            .get(*id)
            .is_some_and(|shape| adapts(objects, shape, |sizing| has_sizing(shape, sizing)))
    };
    ids.iter().copied().filter(is_auto).collect()
}

/// `sizing-auto-modifiers`: from the last one, which is inside of the others, to the first one.
pub fn size_auto(tree: &mut Tree, autos: &[Uuid], objects: &Objects, mut map: BoundsMap) -> Result<()> {
    let known: FxHashSet<Uuid> = autos.iter().copied().collect();
    for id in autos.iter().rev() {
        let Some(board) = objects.get(*id) else { continue };
        let modifiers = auto_modifiers(objects, &map, board)?;
        if modifiers.is_empty() && !has_layout(board, kw::GRID) {
            continue;
        }
        let from = parent_ids(objects, *id).into_iter().find(|parent| known.contains(parent));
        let ids = match from.filter(|from| !is_full_tree(objects, *from)) {
            Some(from) => resolve_subtree(objects, from, *id),
            None => resolve_tree(objects, *id),
        };
        let mut sized = Tree::from_iter([(*id, modifiers)]);
        lay_out_all(&mut sized, objects, &map, &ids)?;
        map = map.transform(&sized);
        merge(tree, &sized);
    }
    Ok(())
}

/// `merge-modif-tree`.
pub fn merge(tree: &mut Tree, other: &Tree) {
    other.iter().for_each(|(id, modifiers)| add_modifiers(tree, *id, modifiers));
}

/// `full-tree?`: with the layers at the center or at the end, all of them move when one grows.
fn is_full_tree(objects: &Objects, id: Uuid) -> bool {
    let partial = [Place::Start, Place::Between, Place::Unsaid];
    objects.get(id).is_some_and(|shape| !partial.contains(&justify(shape)))
}

/// `calc-auto-modifiers`.
fn auto_modifiers(objects: &Objects, map: &BoundsMap, board: &Shape) -> Result<Modifiers> {
    let children: Vec<&Arc<Shape>> = children_of(objects, board).filter(|child| !is_absolute(child)).collect();
    let mut modifiers = Modifiers::default();
    if children.is_empty() || !has_any_layout(board) {
        return Ok(modifiers);
    }
    let bounds = map.get(board.id())?;
    let wanted = if has_layout(board, kw::FLEX) {
        let children: Vec<&Shape> = children.into_iter().map(AsRef::as_ref).collect();
        content_bounds(map, board, &children)?
    } else {
        let children = children.into_iter().map(|child| grid::Child::new(child, map.get(child.id())?));
        grid::content_bounds(map, board, &bounds, &children.collect::<Result<Vec<_>>>()?, false)?
    };
    let (wanted, now) = (Sides::of(&wanted), Sides::of(&bounds));
    let resize = |x: f64, y: f64| Resize {
        by: Point::new(x, y),
        origin: now.origin,
        transform: board.get(kw::TRANSFORM).as_matrix(),
        inverse: board.get(kw::TRANSFORM_INVERSE).as_matrix(),
    };
    if adapts(objects, board, |sizing| width_sizing(board) == sizing) {
        modifiers = modifiers.with_resize(resize(wanted.width / now.width, 1.0))?;
    }
    if adapts(objects, board, |sizing| height_sizing(board) == sizing) {
        modifiers = modifiers.with_resize(resize(1.0, wanted.height / now.height))?;
    }
    Ok(modifiers)
}
