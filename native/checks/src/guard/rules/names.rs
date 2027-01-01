// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Another name.

use penpot_sync_engine::cljs::kw;

use crate::guard::pair::Pair;
use crate::guard::{Kind, Problem};
use crate::plain::brief;

pub fn problem(pair: &Pair) -> Option<Problem> {
    let (was, now) = (pair.was.get(kw::NAME), pair.now.get(kw::NAME));
    (was != now && !pair.asked(Kind::Names) && pair.by_hand(&[kw::NAME_GROUP]))
        .then(|| pair.both.say(pair.was, Kind::Names, format!("{} -> {}", brief(&was), brief(&now))))
}
