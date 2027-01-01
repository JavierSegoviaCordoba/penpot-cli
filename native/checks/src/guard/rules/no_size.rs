// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A layer that is seen and is left without width or height.

use penpot_sync_engine::cljs::{Keyword, js, kw};

use crate::guard::pair::Pair;
use crate::guard::{Kind, Problem};
use crate::plain::{number, selrect, unseen};

/// Less than this cannot be seen.
const LEAST: f64 = 1.5;

pub fn problem(pair: &Pair) -> Option<Problem> {
    let (was, now) = (selrect(pair.was)?, selrect(pair.now)?);
    let kind = pair.now.kind()?;
    let box_like = [kw::FRAME, kw::TEXT, kw::IMAGE].contains(&kind) || kind == Keyword::new("rect");
    let lost = |was: f64, now: f64| was > LEAST && now < LEAST;
    if !box_like || !(lost(was.width, now.width) || lost(was.height, now.height)) || pair.asked(Kind::Sizes) || unseen(pair.both.new, pair.id) {
        return None;
    }
    let size = format!("{}x{}", number(js::round(now.width)), number(js::round(now.height)));
    Some(pair.both.say(pair.now, Kind::Sizes, format!("is left without size: {size}")))
}
