// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Moves layers to another place or parent: `:mov-objects`.

use rustc_hash::FxHashSet;

use super::places::{insert, set_children};
use crate::cljs::{Uuid, kw};
use crate::component::{component_of, in_copy};
use crate::model::Objects;
use crate::model::tree::{is_kind, with_children_ids, with_parents};

/// Nothing moves when one of the layers cannot.
pub fn move_to(objects: &mut Objects, parent_id: Uuid, shapes: &[Uuid], index: Option<usize>, allow_altering_copies: bool) {
    let Some(parent) = objects.get(parent_id).cloned() else { return };
    let can = |id: &Uuid| can_move(objects, *id, parent_id, allow_altering_copies);
    if shapes.is_empty() || !shapes.iter().all(can) {
        return;
    }
    let frame = if is_kind(&parent, kw::FRAME) {
        Some(parent_id)
    } else {
        parent.frame_id()
    };
    let parents_before: Vec<_> = shapes.iter().map(|id| objects.get(*id).and_then(|shape| shape.parent_id())).collect();
    objects.update(parent_id, |parent| set_children(parent, insert(parent.children(), index, shapes)));
    for id in shapes {
        objects.update(*id, |shape| shape.set(kw::PARENT_ID, parent_id));
    }
    for (id, before) in shapes.iter().zip(parents_before) {
        let Some(before) = before.filter(|before| *before != parent_id) else {
            continue;
        };
        objects.update(before, |before| {
            set_children(before, before.children().iter().filter(|child| *child != id).copied().collect())
        });
    }
    for id in shapes {
        set_frame(objects, *id, frame);
    }
}

/// `process-children-reordering`. The ones that are not in the list go first, and a copy does not decide its order.
pub fn reorder(objects: &mut Objects, parent_id: Uuid, shapes: &[Uuid], allow_altering_copies: bool) {
    let Some(parent) = objects.get(parent_id) else { return };
    if in_copy(parent) && !allow_altering_copies {
        return;
    }
    let mut children = parent.children().to_vec();
    children.sort_by_key(|child| shapes.iter().position(|id| id == child));
    if children != parent.children() {
        objects.update(parent_id, |parent| set_children(parent, children));
    }
}

/// `is-valid-move?`.
fn can_move(objects: &Objects, id: Uuid, parent_id: Uuid, allow_altering_copies: bool) -> bool {
    let Some(shape) = objects.get(id) else { return false };
    let inside = with_children_ids(objects, id);
    let copied = |id: Option<Uuid>| id.and_then(|id| objects.get(id)).is_some_and(|shape| in_copy(shape));
    !inside.contains(&parent_id)
        && !nesting_loop(objects, &inside, parent_id)
        && (allow_altering_copies || !(copied(shape.parent_id()) || copied(Some(parent_id))))
}

/// `components-nesting-loop?`: a component would be inside of itself.
fn nesting_loop(objects: &Objects, inside: &[Uuid], parent_id: Uuid) -> bool {
    let above: FxHashSet<Uuid> = with_parents(objects, parent_id).filter_map(|shape| component_of(shape)).collect();
    let mut inside = inside.iter().filter_map(|id| objects.get(*id)).filter_map(|shape| component_of(shape));
    inside.any(|component| above.contains(&component))
}

/// `update-frame-id`: the layers inside of a board keep that board.
fn set_frame(objects: &mut Objects, id: Uuid, frame: Option<Uuid>) {
    let Some(shape) = objects.get(id).cloned() else { return };
    objects.update(id, |shape| shape.set(kw::FRAME_ID, frame));
    if !is_kind(&shape, kw::FRAME) {
        shape.children().iter().for_each(|child| set_frame(objects, *child, frame));
    }
}
