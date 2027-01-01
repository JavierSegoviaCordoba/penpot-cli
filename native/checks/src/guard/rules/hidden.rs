// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A layer that is hidden, or that is seen again.

use penpot_sync_engine::cljs::kw;

use crate::guard::pair::Pair;
use crate::guard::{Kind, Problem};
use crate::plain::swap_slot;

pub fn problem(pair: &Pair) -> Option<Problem> {
    let hidden = pair.now.has(kw::HIDDEN);
    if pair.was.has(kw::HIDDEN) == hidden || pair.asked(Kind::Hidden) {
        return None;
    }
    (pair.by_hand(&[kw::VISIBILITY_GROUP]) || out_of_its_place(pair, hidden))
        .then(|| pair.both.say(pair.was, Kind::Hidden, if hidden { "it is hidden" } else { "it is shown" }))
}

/// A swapped piece has no mark of its own for this: it may only change with the layer of its place.
fn out_of_its_place(pair: &Pair, hidden: bool) -> bool {
    if swap_slot(pair.was).is_none() || pair.was.get(kw::COMPONENT_ID) != pair.now.get(kw::COMPONENT_ID) {
        return false;
    }
    let main = pair.both.write.after.near_main(pair.both.new, pair.now);
    main.is_none_or(|main| main.shape.has(kw::HIDDEN) != hidden)
}
