// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The corners and the size.

use penpot_sync_engine::cljs::{Keyword, kw};

use super::wanted::{CORNERS, Wanted};
use super::{Odd, Sides, compared};
use crate::plain::{HEIGHT, WIDTH, frame_side, is_text, near, sizing, tidy};

fn corner(sides: &Sides, wanted: &Wanted, corner: Keyword) -> Option<Odd> {
    let by_other = wanted.is_by_token(corner) || wanted.is_cornered_as_place(corner);
    (!by_other)
        .then(|| compared(corner, &sides.shape.get(corner), &sides.main.get(corner)))
        .flatten()
}

/// Whether nothing but the component can have given the size.
fn is_of_the_component(sides: &Sides, axis: Keyword) -> bool {
    let in_a_row = || sides.parent.is_some_and(|parent| parent.has(kw::LAYOUT)) && !sides.shape.has(kw::LAYOUT_ITEM_ABSOLUTE);
    let same_parent = || {
        sides
            .main_parent
            .is_some_and(|main_parent| near(frame_side(sides.parent, axis), frame_side(Some(main_parent), axis), 0.6))
    };
    sides.root || sides.swapped || in_a_row() || same_parent()
}

fn size(sides: &Sides, wanted: &Wanted, axis: Keyword) -> Option<Odd> {
    let by_other = is_text(sides.shape) || (sides.root && axis == WIDTH) || wanted.is_sized_as_place(axis) || wanted.is_by_token(axis);
    if sizing(sides.shape, axis) != kw::FIX.into() || by_other || !is_of_the_component(sides, axis) {
        return None;
    }
    let from = if sides.swapped && sides.given.contains(&axis) {
        sides.place
    } else {
        sides.main
    };
    let (has, want) = (frame_side(Some(sides.shape), axis), frame_side(Some(from), axis));
    ((has - want).abs() > 0.6).then(|| Odd {
        attribute: axis,
        has: tidy(&has.into()),
        want: tidy(&want.into()),
    })
}

pub fn odd(sides: &Sides, wanted: &Wanted) -> Vec<Odd> {
    let corners = CORNERS.into_iter().filter_map(|one| corner(sides, wanted, one));
    corners
        .chain([WIDTH, HEIGHT].into_iter().filter_map(|axis| size(sides, wanted, axis)))
        .collect()
}
