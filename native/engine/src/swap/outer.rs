// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The pieces of a copy that nobody swapped in it, but in a component around: `get-outer-swaps` and `get-advanced-refs` of `app.common.types.file`.

use std::sync::Arc;

use rustc_hash::FxHashMap;

use crate::cljs::{Uuid, kw};
use crate::component::{is_head, swap_slot, touch};
use crate::model::tree::children_ids;
use crate::model::{Files, Objects};
use crate::refused::Result;
use crate::sync::Changes;
use crate::sync::find::Found;
use crate::value::{Shape, Value};

use super::refs::{chain, is_inside, remote, touched_of_chain};
use super::related::swap_slot_group;

/// In which main it was swapped, where 1 is the nearest one, and what was there before.
#[derive(Clone, Copy, Debug)]
pub struct Outer {
    pub level: usize,
    pub slot: Uuid,
}

pub type Swaps = FxHashMap<Uuid, Outer>;

/// `get-outer-swaps`
pub fn swaps(files: &Files, objects: &Objects, head: &Arc<Shape>) -> Swaps {
    let base = remote(files, objects, head).map(|main| main.shape.id());
    let inside = children_ids(objects, head.id()).into_iter().filter_map(|id| objects.get(id));
    let heads = inside.filter(|layer| is_head(layer) && swap_slot(layer).is_none());
    heads
        .filter_map(|shape| Some((shape.id(), find(files, Found { shape, objects }, base)?)))
        .collect()
}

/// `find-outer-swap`
fn find(files: &Files, from: Found<'_>, base: Option<Uuid>) -> Option<Outer> {
    let mains = chain(files, from).enumerate().skip(1);
    let mut around = mains.take_while(|(_, main)| !base.is_some_and(|base| is_inside(main, base)));
    around.find_map(|(level, main)| {
        Some(Outer {
            level,
            slot: swap_slot(main.shape)?,
        })
    })
}

struct Advanced {
    id: Uuid,
    shape_ref: Uuid,
    touched: Value,
}

/// `get-advanced-refs`
fn advance(files: &Files, objects: &Objects, head: Uuid, level: usize, id: Uuid, found: &mut Vec<Advanced>) {
    let Some(shape) = objects.get(id) else { return };
    let layer = Found { shape, objects };
    let level = if is_head(shape) {
        // `get-swap-level`
        let swapped = chain(files, layer).take(level).position(|main| swap_slot(main.shape).is_some());
        swapped.unwrap_or(level)
    } else {
        level
    };
    if level == 0 {
        return;
    }
    // `advance-shape-ref`: the last one when there are not so many.
    if let Some(main) = chain(files, layer).skip(1).take(level + 1).last()
        && Some(main.shape.id()) != shape.shape_ref()
    {
        let shape_ref = main.shape.id();
        found.push(Advanced {
            id,
            shape_ref,
            touched: touched_of_chain(files, layer, Some(shape_ref), id != head),
        });
    }
    for child in shape.children() {
        advance(files, objects, head, level, *child, found);
    }
}

/// `repoint-outer-swapped`: the piece and what it has inside are of the component that it was swapped for, and it has the slot of its new place.
pub fn repoint(files: &Files, changes: &mut Changes, objects: &Objects, head: Uuid, level: usize, slot: Option<Uuid>) -> Result<()> {
    let mut found = Vec::new();
    advance(files, objects, head, level, head, &mut found);
    let ids: Vec<Uuid> = found.iter().map(|one| one.id).collect();
    changes.update(&ids, true, |shape| {
        if let Some(one) = found.iter().find(|one| one.id == shape.id()) {
            shape.set(kw::SHAPE_REF, one.shape_ref);
            shape.set(kw::TOUCHED, one.touched.clone());
        }
        if let Some(slot) = slot.filter(|_| shape.id() == head) {
            touch(shape, swap_slot_group(slot));
        }
        Ok(())
    })
}
