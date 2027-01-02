// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.
//! Which layers of a copy only go with it when something moves, and so nobody touched them: `calculate-ignore-tree-wasm`.

use std::sync::Arc;

use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::component::{component_shape, in_copy, is_head, is_root_of_component};
use penpot_sync_engine::geom::number::close;
use penpot_sync_engine::model::{Objects, tree};
use penpot_sync_engine::value::{Matrix, Point, Shape};
use rustc_hash::FxHashMap;

type Layer = Arc<Shape>;

struct Walk<'a> {
    before: &'a Objects,
    after: &'a Objects,
    /// The place of each layer that moves among all of them.
    order: FxHashMap<Uuid, usize>,
    still: FxHashMap<Uuid, bool>,
}

/// `moved`: the layers that have a transform, in their order.
pub fn still(before: &Objects, after: &Objects, moved: &[Uuid]) -> FxHashMap<Uuid, bool> {
    let order: FxHashMap<Uuid, usize> = moved.iter().enumerate().map(|(at, id)| (*id, at)).collect();
    let mut walk = Walk {
        before,
        after,
        order,
        still: FxHashMap::default(),
    };
    for id in moved {
        if tree::parent_ids(before, *id).iter().any(|parent| walk.order.contains_key(parent)) {
            continue;
        }
        if let Some(layer) = before.get(*id) {
            let parent = layer.parent_id().and_then(|parent| before.get(parent));
            let component = parent.and_then(|parent| component_shape(before, parent, true));
            walk.go(layer, top(layer, parent, component), None);
        }
    }
    walk.still
}

/// `component-shape`
fn top<'a>(layer: &'a Layer, parent: Option<&Layer>, component: Option<&'a Layer>) -> Option<&'a Layer> {
    if layer.id() == Uuid::ZERO {
        return None;
    }
    let is_top = is_root_of_component(layer) || (is_head(layer) && !parent.is_some_and(|parent| in_copy(parent)));
    if is_top { Some(layer) } else { component }
}

impl<'a> Walk<'a> {
    fn go(&mut self, layer: &'a Layer, component: Option<&'a Layer>, last: Option<(usize, &'a Layer)>) {
        let at = self.order.get(&layer.id()).copied();
        let last = match (at, component) {
            (Some(at), Some(component)) if last.is_none_or(|(last, _)| at > last) => Some((at, component)),
            _ => last,
        };
        if let (Some((_, root)), true) = (last, in_copy(layer)) {
            let goes_with_it = self.goes_with(layer, root).unwrap_or_default();
            self.still.insert(layer.id(), goes_with_it);
        }
        for child in layer.children().iter().filter_map(|id| self.before.get(*id)) {
            self.go(child, top(child, Some(layer), component), last);
        }
    }

    /// `check-delta`
    fn goes_with(&self, layer: &Layer, root: &Layer) -> Option<bool> {
        let (layer_after, root_after) = (self.after.get(layer.id())?, self.after.get(root.id())?);
        let center = |layer: &Layer| layer.selrect().map(|rect| rect.center());
        let inverse = |layer: &Layer| layer.get(kw::TRANSFORM_INVERSE).as_matrix().unwrap_or(Matrix::UNIT);
        let from = |layer: &Layer, root: &Layer| -> Option<Point> { Some(center(layer)?.minus(center(root)?).transform(&inverse(root))) };
        let (was, is) = (from(layer, root)?, from(layer_after, root_after)?);
        let turn = |layer: &Layer, root: &Layer| {
            let own = layer.get(kw::TRANSFORM).as_matrix().unwrap_or(Matrix::UNIT);
            if layer.id() == root.id() { own } else { inverse(root).times(&own) }
        };
        let (rect, rect_after) = (layer.selrect()?, layer_after.selrect()?);
        Some(
            (was.x - is.x).abs() < 1.0
                && (was.y - is.y).abs() < 1.0
                && close(rect.width, rect_after.width)
                && close(rect.height, rect_after.height)
                && turn(layer, root).close(&turn(layer_after, root_after)),
        )
    }
}
