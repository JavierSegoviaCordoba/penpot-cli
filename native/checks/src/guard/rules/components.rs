// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Another component in the place of a swapped piece.

use penpot_sync_engine::cljs::kw;
use penpot_sync_engine::component::in_copy;

use crate::guard::pair::Pair;
use crate::guard::{Kind, Problem};
use crate::plain::swap_slot;

pub fn problem(pair: &Pair) -> Option<Problem> {
    let same = pair.was.get(kw::COMPONENT_ID) == pair.now.get(kw::COMPONENT_ID);
    let chosen = !in_copy(pair.was) || swap_slot(pair.was).is_some() || swap_slot(pair.now).is_some();
    (!same && !pair.asked(Kind::Components) && chosen).then(|| pair.both.say(pair.was, Kind::Components, "the swapped piece or variant changes"))
}
