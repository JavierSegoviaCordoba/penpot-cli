// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A layer that comes out of the board where it was inside.

use penpot_sync_engine::cljs::kw;
use penpot_sync_engine::value::{Rect, Shape, Value};

use crate::guard::pair::Pair;
use crate::guard::{Kind, Problem};
use crate::plain::{is_frame, selrect, text, unseen};

fn inside(one: Option<&Rect>, other: Option<&Rect>) -> bool {
    let (Some(one), Some(other)) = (one, other) else { return false };
    one.x >= other.x - 1.0
        && one.y >= other.y - 1.0
        && one.x + one.width <= other.x + other.width + 1.0
        && one.y + one.height <= other.y + other.height + 1.0
}

/// A gap with nothing in it.
fn is_a_gap(shape: &Shape) -> bool {
    let empty = |key| shape.get(key).items().is_some_and(<[_]>::is_empty) || matches!(shape.get(key), Value::Fills(fills) if fills.0.is_empty());
    shape.children().is_empty() && empty(kw::FILLS) && empty(kw::STROKES) && is_frame(shape)
}

/// A centred piece of its row, a little taller than it: it goes out the same above and below, as designed.
fn is_centred_in_a_row(shape: &Shape, parent: &Shape) -> bool {
    let is = |key, value: &str| parent.get(key).as_keyword().is_some_and(|found| found.name() == value);
    let direction = is(kw::LAYOUT_FLEX_DIR, "row") || is(kw::LAYOUT_FLEX_DIR, "row-reverse");
    let (Some(rect), Some(around)) = (selrect(shape), selrect(parent)) else {
        return false;
    };
    is(kw::LAYOUT, "flex")
        && is(kw::LAYOUT_ALIGN_ITEMS, "center")
        && direction
        && rect.height - around.height <= 4.0
        && rect.x >= around.x - 1.0
        && rect.x + rect.width <= around.x + around.width + 1.0
}

fn is_absolute(shape: &Shape) -> bool {
    shape.get(kw::LAYOUT_ITEM_ABSOLUTE) == true.into() || shape.has(kw::HIDDEN)
}

pub fn problem(pair: &Pair) -> Option<Problem> {
    let (old, new) = (pair.old_parent()?, pair.new_parent()?);
    if old.id() != new.id() || !is_frame(new) || Some(new.id()) == old.frame_id() || pair.asked(Kind::Outside) {
        return None;
    }
    let free = is_absolute(pair.now) || is_a_gap(pair.now) || is_centred_in_a_row(pair.now, new) || unseen(pair.both.new, pair.id);
    let was_inside = inside(selrect(pair.was).as_ref(), selrect(old).as_ref());
    if free || !was_inside || inside(selrect(pair.now).as_ref(), selrect(new).as_ref()) {
        return None;
    }
    Some(
        pair.both
            .say(pair.now, Kind::Outside, format!("comes out of {}", text(&new.get(kw::NAME)))),
    )
}
