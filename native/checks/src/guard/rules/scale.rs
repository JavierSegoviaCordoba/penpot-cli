// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A drawing that went with the size of its frame and does not any more.

use penpot_sync_engine::cljs::js;
use penpot_sync_engine::component::in_copy;
use penpot_sync_engine::value::Rect;

use crate::guard::pair::Pair;
use crate::guard::{Kind, Problem};
use crate::keep::scale::out_of_scale;
use crate::plain::{number, selrect};

/// Its size, with two decimals, and where it is: either may be the wrong one.
fn place(rect: &Rect) -> String {
    let side = |length: f64| number(js::round(100.0 * length) / 100.0);
    let at = |place: f64| number(js::round(place));
    format!("{}x{} at {},{}", side(rect.width), side(rect.height), at(rect.x), at(rect.y))
}

pub fn problem(pair: &Pair) -> Option<Problem> {
    if !in_copy(pair.now) || pair.asked(Kind::Sizes) || selrect(pair.was) == selrect(pair.now) {
        return None;
    }
    let (both, after) = (pair.both, pair.both.write.after);
    let right = out_of_scale(both.new, pair.now, |shape| after.near_main(both.new, shape))?;
    if out_of_scale(both.old, pair.was, |shape| both.was.near_main(both.old, shape)).is_some() {
        return None;
    }
    let what = format!(
        "does not go with the size of its frame: {}, it should be {}",
        place(&selrect(pair.now)?),
        place(&right)
    );
    Some(both.say(pair.now, Kind::Sizes, what))
}
