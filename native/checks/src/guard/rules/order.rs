// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The layers inside of one, in another order.

use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::component::{in_copy, touched_group};
use penpot_sync_engine::value::Shape;
use rustc_hash::FxHashSet;

use crate::guard::pair::Pair;
use crate::guard::{Kind, Problem};

/// Of the ones that both have. A page can have thousands.
fn same_order(shape: &Shape, other: &Shape) -> bool {
    if shape.children() == other.children() {
        return true;
    }
    let common = |shape: &Shape, other: &Shape| {
        let there: FxHashSet<Uuid> = other.children().iter().copied().collect();
        shape.children().iter().copied().filter(|id| there.contains(id)).collect::<Vec<_>>()
    };
    common(shape, other) == common(other, shape)
}

pub fn problem(pair: &Pair) -> Option<Problem> {
    let chosen = !in_copy(pair.was) || touched_group(pair.was, kw::SHAPES_GROUP);
    (chosen && !pair.asked(Kind::Order) && !same_order(pair.was, pair.now))
        .then(|| pair.both.say(pair.was, Kind::Order, "its layers change their order"))
}
