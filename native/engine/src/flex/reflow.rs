// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Which layers have to be laid out again, and in which order: `app.common.geom.shapes.tree-seq`.

use std::sync::Arc;

use super::layout::{Sizing, has_sizing, is_reverse};
use crate::cljs::{Uuid, kw};
use crate::component::{has_any_layout, has_layout};
use crate::model::Objects;
use crate::model::tree::is_kind;
use crate::value::Shape;

/// `invalid-geometry?`.
pub fn is_invalid(shape: &Shape) -> bool {
    let sizes = shape.selrect().map(|rect| [rect.x, rect.y, rect.width, rect.height]);
    let points = shape.points().unwrap_or_default();
    sizes.iter().flatten().any(|number| number.is_nan()) || points.iter().any(|point| point.x.is_nan() || point.y.is_nan())
}

/// `get-immediate-children`.
pub fn children_of<'a>(objects: &'a Objects, parent: &'a Shape) -> impl Iterator<Item = &'a Arc<Shape>> {
    let children = parent.children().iter().filter_map(|id| objects.get(*id));
    children.filter(|child| !is_invalid(child))
}

/// `get-children-seq`: a layer and then what is inside of it, in the order in which a reversed layout shows it.
fn with_children(objects: &Objects, id: Uuid) -> Vec<Uuid> {
    let (mut found, mut pending) = (Vec::new(), vec![id]);
    while let Some(id) = pending.pop() {
        found.push(id);
        let Some(shape) = objects.get(id) else { continue };
        if has_layout(shape, kw::FLEX) && is_reverse(shape) {
            pending.extend(shape.children());
        } else {
            pending.extend(shape.children().iter().rev());
        }
    }
    found
}

/// `get-reflow-root`: the board from where everything has to be laid out again when this layer changes.
fn reflow_root(objects: &Objects, id: Uuid) -> Uuid {
    let (mut current, mut root) = (id, id);
    while let Some(shape) = objects.get(current).filter(|_| current != Uuid::ZERO) {
        let Some(id) = shape.parent_id() else { break };
        match objects.get(id) {
            Some(parent) if has_any_layout(parent) && has_sizing(parent, Sizing::Auto) => root = id,
            Some(parent) if has_any_layout(parent) => return id,
            Some(parent) if is_kind(parent, kw::FRAME) => break,
            _ => {}
        }
        current = id;
    }
    root
}

/// `resolve-tree` for one layer, which is never the root of the page.
pub fn resolve_tree(objects: &Objects, id: Uuid) -> Vec<Uuid> {
    with_children(objects, reflow_root(objects, id))
}

/// `resolve-subtree`: what is between both, and everything inside of the second one.
pub fn resolve_subtree(objects: &Objects, from: Uuid, to: Uuid) -> Vec<Uuid> {
    let mut ids = with_children(objects, from);
    if let Some(at) = ids.iter().position(|id| *id == to) {
        ids.truncate(at + 1);
    }
    ids.extend(with_children(objects, to).into_iter().skip(1));
    ids
}
