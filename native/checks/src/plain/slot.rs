// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `get-swap-slot` of a layer that has more than one: the first one in the order of the set.

use penpot_sync_engine::cljs::{Uuid, hash, kw};
use penpot_sync_engine::value::{Shape, Value};

const GROUP: &str = "swap-slot-";
/// A set with more things than this does not keep the order in which they were put.
const IN_ORDER: usize = 8;

/// The layer of the component whose place this one has, when it was swapped.
pub fn swap_slot(shape: &Shape) -> Option<Uuid> {
    let touched = shape.get(kw::TOUCHED);
    let groups: Vec<_> = touched.items()?.iter().filter_map(Value::as_keyword).collect();
    let hashed = groups.len() > IN_ORDER;
    let slots = groups.into_iter().filter(|group| group.name().starts_with(GROUP));
    let slot = if hashed {
        slots.min_by_key(|group| hash::walk_order(group.hash_code()))
    } else {
        { slots }.next()
    }?;
    Uuid::parse(&slot.name()[GROUP.len()..])
}
