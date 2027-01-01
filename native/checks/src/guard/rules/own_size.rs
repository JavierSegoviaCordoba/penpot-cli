// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A size that no component changed, no layout gives and no mark says: it may not go in silence.

use penpot_sync_engine::cljs::{js, kw};
use penpot_sync_engine::component::{in_copy, touched_group};

use crate::guard::pair::Pair;
use crate::guard::{Kind, Problem, Size};
use crate::plain::{is_text, number};

fn said(size: &Size) -> String {
    format!("{}x{}", number(js::round(size.width)), number(js::round(size.height)))
}

pub fn problem(pair: &Pair) -> Option<Problem> {
    let (was, now) = (pair.was, pair.now);
    if !in_copy(now) || was.shape_ref() != now.shape_ref() || is_text(now) || pair.asked(Kind::Sizes) {
        return None;
    }
    let (old_parent, new_parent) = (pair.old_parent()?, pair.new_parent()?);
    let free = !new_parent.has(kw::LAYOUT) || now.has(kw::LAYOUT_ITEM_ABSOLUTE);
    if !free || touched_group(now, kw::GEOMETRY_GROUP) || now.has(kw::COMPONENT_ROOT) || now.has(kw::LAYOUT) {
        return None;
    }
    let (size_was, size_now) = (Size::of(was)?, Size::of(now)?);
    if !size_was.is_apart(&size_now) || Size::of(old_parent)?.is_apart(&Size::of(new_parent)?) {
        return None;
    }
    let main = pair.both.write.after.ref_of(pair.both.new, now)?;
    if pair.both.write.sizes_before.changed(main.shape.id(), &main.shape) {
        return None;
    }
    let what = format!(
        "a size of its own goes away, and its component did not change: {} -> {}",
        said(&size_was),
        said(&size_now)
    );
    Some(pair.both.say(now, Kind::Sizes, what))
}
