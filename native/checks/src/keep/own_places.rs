// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The place of the pieces of a copy in a frame without layout. An update leaves some of them where they were on the page, or moves them twice: once
//! with their component and once with their frame, that goes with what grew or went away above it. The piece comes out of its frame.

use std::sync::Arc;

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::component::{has_any_layout, in_copy, is_absolute, touched_group};
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::value::{Rect, Shape};
use rustc_hash::FxHashSet;

use crate::design::{Design, Main};
use crate::guard::in_order;
use crate::plain::{is_frame, is_text, near, selrect, turned};

/// Less than this is the same place or the same length.
const LEAST: f64 = 0.02;

/// Where a layer has to be, with the size that it has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moved {
    pub layer: Uuid,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// From one corner to the other.
type Apart = (f64, f64);

fn apart(one: &Rect, other: &Rect) -> Apart {
    (one.x - other.x, one.y - other.y)
}

fn same_place(one: Apart, other: Apart) -> bool {
    near(one.0, other.0, LEAST) && near(one.1, other.1, LEAST)
}

fn same_size(one: &Rect, other: &Rect) -> bool {
    near(one.width, other.width, LEAST) && near(one.height, other.height, LEAST)
}

/// How far from the corner of its frame the component puts a layer: what its constraints say when the frame has another size than there. Nil when its
/// size goes with the one of the frame, or is not the one of the component.
fn by_component(shape: &Shape, frame: &Shape, main: &Main) -> Option<Apart> {
    let main_frame = main.parent()?;
    let (now, around, own, main_around) = (selrect(shape)?, selrect(frame)?, selrect(&main.shape)?, selrect(main_frame)?);
    if [shape, frame, &main.shape, main_frame].into_iter().any(turned) || !same_size(&now, &own) {
        return None;
    }
    let side = |from: f64, more: f64, constraint: Keyword| match shape.get(constraint).as_keyword() {
        Some(kw::CENTER) => Some(from + more / 2.0),
        Some(kw::RIGHT | kw::BOTTOM) => Some(from + more),
        Some(kw::SCALE | kw::LEFTRIGHT | kw::TOPBOTTOM) => None,
        _ => Some(from),
    };
    let (x, y) = apart(&own, &main_around);
    Some((
        side(x, around.width - main_around.width, kw::CONSTRAINTS_H)?,
        side(y, around.height - main_around.height, kw::CONSTRAINTS_V)?,
    ))
}

/// The places of a page where each piece that an update moved in its frame has to be. One with a place of its own goes back to it, and any other one goes
/// where its component says; what is in `asked` was moved on purpose. One whose size went with the one of its frame is not here.
pub fn moved(was: &Objects, now: &Objects, design: &Design, asked: &FxHashSet<Uuid>) -> Vec<Moved> {
    let one = |(id, shape): (Uuid, &Arc<Shape>)| {
        let (before, frame, old) = (was.get(id)?, now.get(shape.parent_id()?)?, was.get(shape.parent_id()?)?);
        let free = !has_any_layout(frame) || is_absolute(shape);
        let looked_at = !Arc::ptr_eq(shape, before) && Some(frame.id()) == before.parent_id() && in_copy(shape) && !is_text(shape);
        if !looked_at || !is_frame(frame) || !in_copy(frame) || !free {
            return None;
        }
        let (rect, rect_was, around, around_was) = (selrect(shape)?, selrect(before)?, selrect(frame)?, selrect(old)?);
        let (is, before) = (apart(&rect, &around), apart(&rect_was, &around_was));
        if same_place(before, is) {
            return None;
        }
        let right = if touched_group(shape, kw::GEOMETRY_GROUP) {
            let same = same_size(&rect, &rect_was) && same_size(&around, &around_was) && frame.get(kw::ROTATION) == old.get(kw::ROTATION);
            (same && !asked.contains(&id)).then_some(before)
        } else {
            by_component(shape, frame, &design.near_main(now, shape)?)
        }?;
        (!same_place(right, is)).then_some(Moved {
            layer: id,
            x: around.x + right.0,
            y: around.y + right.1,
            width: rect.width,
            height: rect.height,
        })
    };
    in_order(now).into_iter().filter_map(one).collect()
}
