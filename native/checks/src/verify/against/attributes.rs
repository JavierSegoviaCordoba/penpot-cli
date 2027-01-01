// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The layout of a layer, and its place in the one of its parent.

use penpot_sync_engine::cljs::{Keyword, kw};
use penpot_sync_engine::value::{Map, Shape, Value};

use super::wanted::Wanted;
use super::{Odd, Sides, compared};
use crate::plain::{HEIGHT, WIDTH, sizing};

pub const OF_A_BOX: [Keyword; 11] = [
    kw::LAYOUT,
    kw::LAYOUT_FLEX_DIR,
    kw::LAYOUT_ALIGN_ITEMS,
    kw::LAYOUT_JUSTIFY_CONTENT,
    kw::LAYOUT_ALIGN_CONTENT,
    kw::LAYOUT_WRAP_TYPE,
    kw::LAYOUT_GAP,
    kw::LAYOUT_PADDING,
    kw::LAYOUT_GRID_DIR,
    kw::LAYOUT_GRID_ROWS,
    kw::LAYOUT_GRID_COLUMNS,
];
pub const OF_A_PLACE: [Keyword; 7] = [
    kw::LAYOUT_ITEM_MARGIN,
    kw::LAYOUT_ITEM_ALIGN_SELF,
    kw::LAYOUT_ITEM_ABSOLUTE,
    kw::LAYOUT_ITEM_MIN_W,
    kw::LAYOUT_ITEM_MAX_W,
    kw::LAYOUT_ITEM_MIN_H,
    kw::LAYOUT_ITEM_MAX_H,
];

/// The attributes that a token can have and that are in this one.
fn tokens_of(attribute: Keyword) -> &'static [Keyword] {
    match attribute {
        kw::LAYOUT_ITEM_MARGIN => &[kw::M1, kw::M2, kw::M3, kw::M4],
        kw::LAYOUT_GAP => &[kw::ROW_GAP, kw::COLUMN_GAP],
        kw::LAYOUT_PADDING => &[kw::P1, kw::P2, kw::P3, kw::P4],
        kw::LAYOUT_ITEM_MIN_W => &[kw::LAYOUT_ITEM_MIN_W],
        kw::LAYOUT_ITEM_MAX_W => &[kw::LAYOUT_ITEM_MAX_W],
        kw::LAYOUT_ITEM_MIN_H => &[kw::LAYOUT_ITEM_MIN_H],
        kw::LAYOUT_ITEM_MAX_H => &[kw::LAYOUT_ITEM_MAX_H],
        _ => &[],
    }
}

/// Without what its tokens say.
fn without_tokens(value: Value, tokens: &[Keyword], wanted: &Wanted) -> Value {
    if let Value::Map(map) = value {
        let mut left: Map = (*map).clone();
        for token in tokens.iter().filter(|token| wanted.is_by_token(**token)) {
            left.remove(&(*token).into());
        }
        return Value::Map(left.into());
    }
    if tokens.iter().any(|token| wanted.is_same(*token)) {
        Value::Nil
    } else {
        value
    }
}

fn of(sides: &Sides, attribute: Keyword, from: &Shape, wanted: &Wanted) -> Option<Odd> {
    let plain = |shape: &Shape| without_tokens(shape.get(attribute), tokens_of(attribute), wanted);
    compared(attribute, &plain(sides.shape), &plain(from))
}

fn modes(sides: &Sides, place: &Shape) -> [Option<Odd>; 2] {
    let of = |axis| (sizing(sides.shape, axis), sizing(place, axis));
    let (width, height) = (of(WIDTH), of(HEIGHT));
    let fill = Value::from(kw::FILL);
    let any_height = height.0 == fill && (sides.root || height.1 == fill);
    [
        (!sides.root).then(|| compared(Keyword::new("width-mode"), &width.0, &width.1)).flatten(),
        (!any_height)
            .then(|| compared(Keyword::new("height-mode"), &height.0, &height.1))
            .flatten(),
    ]
}

pub fn odd(sides: &Sides, wanted: &Wanted) -> Vec<Odd> {
    let place = if sides.swapped { sides.place } else { sides.main };
    let mut found: Vec<_> = OF_A_BOX
        .iter()
        .filter_map(|attribute| of(sides, *attribute, sides.main, wanted))
        .collect();
    if !sides.root {
        found.extend(OF_A_PLACE.iter().filter_map(|attribute| of(sides, *attribute, place, wanted)));
    }
    found.extend(modes(sides, place).into_iter().flatten());
    found
}
