// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A link that a layer loses.

use penpot_sync_engine::cljs::kw;
use penpot_sync_engine::value::Shape;

use crate::guard::pair::Pair;
use crate::guard::{Kind, Problem};

fn links(shape: &Shape) -> usize {
    shape.get(kw::INTERACTIONS).items().map_or(0, <[_]>::len)
}

pub fn problem(pair: &Pair) -> Option<Problem> {
    (links(pair.now) < links(pair.was) && !pair.asked(Kind::Links)).then(|| pair.both.say(pair.was, Kind::Links, "loses a link"))
}
