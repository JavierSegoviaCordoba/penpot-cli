// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What keeps its own place in a copy follows its parent when this one moves or changes its size: `generate-follow-parent` and its neighbours.

use super::builder::Changes;
use super::place::corner;
use crate::cljs::Uuid;
use crate::geom::{Bounds, Modifiers, Tree, child_modifiers, follow_tree, move_shape};
use crate::model::Container;
use crate::model::tree::with_children_ids;
use crate::refused::{Refused, Result};
use crate::value::{Point, Shape};

/// A parent before and after the sync.
#[derive(Clone, Copy)]
pub struct ParentChange<'a> {
    pub before: &'a Shape,
    pub after: &'a Shape,
}

/// `follow-parent-modifiers`: what a child does because of what its parent did.
pub fn modifiers(child: &Shape, parent: ParentChange<'_>) -> Result<Modifiers> {
    let modifiers = Modifiers::between(parent.before, parent.after)?;
    if modifiers.only_moves() {
        return Ok(modifiers);
    }
    child_modifiers(
        parent.before,
        child,
        &modifiers,
        &corners(child)?,
        &corners(parent.before)?,
        &corners(parent.after)?,
    )
}

fn corners(shape: &Shape) -> Result<Bounds> {
    let corners = shape.points().and_then(|points| points.try_into().ok());
    corners.ok_or_else(|| Refused::new("a layer does not have four corners"))
}

/// `update-geometry-untouched`, over the layers as they were when the sync of this copy began.
pub fn update_geometry(changes: &mut Changes, container: &Container, ids: &[Uuid], update: impl FnMut(&mut Shape) -> Result<()>) -> Result<()> {
    let mut own = Changes::new(container);
    own.update(ids, true, update)?;
    changes.concat(own);
    Ok(())
}

/// `generate-follow-parent`. `delta` says how much more the layer moves, once it follows its parent.
pub fn follow_parent(
    changes: &mut Changes,
    container: &Container,
    child: &Shape,
    parent: ParentChange<'_>,
    delta: impl FnOnce(&Shape) -> Result<Point>,
) -> Result<()> {
    let ids = with_children_ids(&container.objects, child.id());
    let modifiers = modifiers(child, parent)?;
    let tree = if modifiers.is_empty() {
        Tree::default()
    } else {
        follow_tree(&container.objects, child.id(), modifiers)?
    };
    let follow = |shape: &mut Shape| tree.get(&shape.id()).map_or(Ok(()), |modifiers| modifiers.apply(shape));
    let mut followed = child.clone();
    follow(&mut followed)?;
    let delta = delta(&followed)?;
    if tree.is_empty() && delta.almost_zero() {
        return Ok(());
    }
    update_geometry(changes, container, &ids, |shape| {
        follow(shape)?;
        move_shape(shape, delta)
    })
}

/// `geometry-sync-delta`: from where a layer is to where its main puts it.
pub fn distance(shape: &Shape, placed: &Shape) -> Result<Point> {
    Ok(corner(placed)?.minus(corner(shape)?))
}
