// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Adds and deletes layers: `add-shape` and `delete-shape` of `app.common.types.shape-tree`.

use std::sync::Arc;

use crate::cljs::{Uuid, kw};
use crate::component::in_copy;
use crate::model::Objects;
use crate::model::tree::children_ids;
use crate::value::{Shape, Value};

pub fn set_children(shape: &mut Shape, children: Vec<Uuid>) {
    shape.set(kw::SHAPES, Value::vector(children.into_iter().map(Value::Uuid).collect()));
}

/// `insert-at-index`, and at the end without an index.
pub fn insert(children: &[Uuid], index: Option<usize>, new: &[Uuid]) -> Vec<Uuid> {
    let Some(index) = index else {
        let mut children = children.to_vec();
        for id in new {
            if !children.contains(id) {
                children.push(*id);
            }
        }
        return children;
    };
    let (before, after) = children.split_at(index.min(children.len()));
    let others = |ids: &[Uuid]| ids.iter().filter(|id| !new.contains(id)).copied().collect::<Vec<_>>();
    [others(before), new.to_vec(), others(after)].concat()
}

/// `add-shape`. A parent that is not there is the root of the page.
pub fn add(
    objects: &mut Objects,
    id: Uuid,
    shape: &Arc<Shape>,
    frame: Option<Uuid>,
    parent: Option<Uuid>,
    index: Option<usize>,
    ignore_touched: bool,
) {
    let there = |id: Option<Uuid>| id.filter(|id| objects.contains(*id)).unwrap_or(Uuid::ZERO);
    let (parent, frame) = (there(parent), there(frame));
    let mut shape = shape.as_ref().clone();
    shape.set(kw::FRAME_ID, frame);
    shape.set(kw::PARENT_ID, parent);
    shape.set(kw::ID, id);
    objects.set(id, shape);
    if id == parent {
        return;
    }
    objects.update(parent, |parent| {
        if !parent.children().contains(&id) {
            set_children(parent, insert(parent.children(), index, &[id]));
        }
        if in_copy(parent) && !ignore_touched {
            parent.remove(kw::REMOTE_SYNCED);
        }
    });
}

/// `delete-shape`, with everything inside.
pub fn delete(objects: &mut Objects, id: Uuid, ignore_touched: bool) {
    let Some(shape) = objects.get(id) else { return };
    let parent = shape.parent_id().or(shape.frame_id());
    let inside = children_ids(objects, id);
    objects.remove(id);
    inside.into_iter().for_each(|id| objects.remove(id));
    let Some(parent) = parent else { return };
    objects.update(parent, |parent| {
        set_children(parent, parent.children().iter().filter(|child| **child != id).copied().collect());
        if in_copy(parent) && !ignore_touched {
            parent.remove(kw::REMOTE_SYNCED);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn where_a_layer_goes() {
        let ids = |ids: &[u64]| ids.iter().map(|n| Uuid::numbered(*n)).collect::<Vec<_>>();
        assert_eq!(insert(&ids(&[1, 2, 3]), Some(1), &ids(&[9])), ids(&[1, 9, 2, 3]));
        assert_eq!(insert(&ids(&[1, 2, 3]), Some(2), &ids(&[1])), ids(&[2, 1, 3]));
        assert_eq!(insert(&ids(&[1, 2]), Some(7), &ids(&[9])), ids(&[1, 2, 9]));
        assert_eq!(insert(&ids(&[1, 2]), None, &ids(&[1, 9])), ids(&[1, 2, 9]));
    }
}
