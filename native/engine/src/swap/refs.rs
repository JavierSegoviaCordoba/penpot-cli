// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The mains of a layer, from the nearest one to the last: what `app.common.types.file` says of a chain of `:shape-ref`.

use std::sync::Arc;

use crate::cljs::{Keyword, Uuid, kw};
use crate::component::{component_shape, head_shape, touch, touched};
use crate::model::tree::{children_ids, with_parents};
use crate::model::{Files, Objects};
use crate::sync::find::{Found, component_of_head, find_ref_shape, ref_shape};
use crate::value::{Shape, Value};

use super::related::is_swap_slot;

/// More mains than this, one of another, are a loop.
const MOST_LEVELS: usize = 100;

/// The layer, and then each one that it refers to.
pub fn chain<'a>(files: &'a Files, from: Found<'a>) -> impl Iterator<Item = Found<'a>> {
    let next = |now: &Found<'a>| find_ref_shape(files, now.objects, now.shape);
    std::iter::successors(Some(from), next).take(MOST_LEVELS)
}

/// `find-remote-shape`: the layer of the component that is not a copy.
pub fn remote<'a>(files: &'a Files, objects: &'a Objects, shape: &'a Arc<Shape>) -> Option<Found<'a>> {
    let next = |now: &Found<'a>| {
        now.shape.shape_ref()?;
        let of = |head: Option<&Arc<Shape>>| {
            let (file, component) = component_of_head(files, head?, true)?;
            ref_shape(file, component, now.shape)
        };
        of(component_shape(now.objects, now.shape, false)).or_else(|| of(head_shape(now.objects, now.shape)))
    };
    let mut last = Found { shape, objects };
    for _ in 0..MOST_LEVELS {
        last = next(&last)?;
        if last.shape.shape_ref().is_none() {
            return Some(last);
        }
    }
    None
}

/// `find-shape-ref-child-of`: the first main of the layer that is inside of `parent`.
pub fn main_inside<'a>(files: &'a Files, from: Found<'a>, parent: Uuid) -> Option<Found<'a>> {
    chain(files, from).skip(1).find(|main| is_inside(main, parent))
}

pub fn is_inside(layer: &Found<'_>, parent: Uuid) -> bool {
    with_parents(layer.objects, layer.shape.id()).any(|above| above.id() == parent)
}

/// `get-touched-from-ref-chain-until-target-ref`
pub fn touched_of_chain(files: &Files, from: Found<'_>, until: Option<Uuid>, with_slots: bool) -> Value {
    let mut all = Shape::default();
    let groups = |shape: &Shape| -> Vec<Keyword> {
        let touched = shape.get(kw::TOUCHED);
        touched.items().unwrap_or_default().iter().filter_map(Value::as_keyword).collect()
    };
    groups(from.shape).into_iter().for_each(|group| touch(&mut all, group));
    let mut ended = until == Some(from.shape.id());
    for main in chain(files, from).skip(1) {
        if ended {
            break;
        }
        for group in groups(main.shape) {
            if with_slots || !is_swap_slot(group) {
                touch(&mut all, group);
            }
        }
        ended = until == Some(main.shape.id());
    }
    all.get(kw::TOUCHED)
}

/// `find-next-related-swap-shape-id`: the piece of this head that was in the place of a slot.
pub fn piece_of_slot(files: &Files, head: &Shape, slot: Uuid) -> Option<Uuid> {
    fn find(files: &Files, head: &Shape, slot: Uuid, left: usize) -> Option<Uuid> {
        let (file, component) = component_of_head(files, head, true)?;
        let objects = &file.container_of(component)?.objects;
        let children = children_ids(objects, head.id());
        if children.contains(&slot) {
            return Some(slot);
        }
        let main = find_ref_shape(files, objects, head)?;
        let next = find(files, main.shape, slot, left.checked_sub(1)?)?;
        children
            .into_iter()
            .find(|id| objects.get(*id).is_some_and(|child| child.shape_ref() == Some(next)))
    }
    find(files, head, slot, MOST_LEVELS)
}

pub fn has_touched(groups: &Value, group: Option<Keyword>) -> bool {
    group.is_some_and(|group| touched(groups, group))
}
