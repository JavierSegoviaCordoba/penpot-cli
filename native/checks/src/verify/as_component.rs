// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What a layer has to take to be as its component says, {attribute of the layer: value, nil when it goes away}; nil when that is not one plain
//! value. A size only when nothing else can have given it: not to a whole copy, a swapped piece or a piece of a row, that a person has to look at.

use penpot_sync_engine::cljs::{Keyword, kw};
use penpot_sync_engine::value::{Shape, Value};

use super::against::{OF_A_BOX, OF_A_PLACE, Odd, Sides};
use crate::plain::{HEIGHT, WIDTH, is_text};

fn one(key: Keyword, from: &Shape) -> Value {
    Value::map([(key, from.get(key))])
}

/// With the token goes the number, so that it is right also where the page does not work it out again.
fn of_a_token(token: Keyword, main: &Shape, place: &Shape) -> Value {
    match token {
        kw::M1 | kw::M2 | kw::M3 | kw::M4 => one(kw::LAYOUT_ITEM_MARGIN, place),
        kw::P1 | kw::P2 | kw::P3 | kw::P4 => one(kw::LAYOUT_PADDING, main),
        kw::ROW_GAP | kw::COLUMN_GAP => one(kw::LAYOUT_GAP, main),
        kw::R1 | kw::R2 | kw::R3 | kw::R4 | kw::OPACITY => one(token, main),
        _ if is_text(main) => Value::Nil,
        kw::FILL => one(kw::FILLS, main),
        kw::SHADOW => one(kw::SHADOW, main),
        token if token.name().starts_with("stroke") => one(kw::STROKES, main),
        _ => Value::Nil,
    }
}

pub fn take(odd: &Odd, sides: &Sides, sized: bool) -> Value {
    let main = sides.main;
    let place = if sides.swapped { sides.place } else { main };
    let attribute = odd.attribute;
    if let Some(token) = attribute.name().strip_prefix("token-") {
        return of_a_token(Keyword::new(token), main, place);
    }
    match attribute {
        WIDTH | HEIGHT => {
            if sized {
                Value::map([(attribute, odd.want.clone())])
            } else {
                Value::Nil
            }
        }
        attribute if OF_A_BOX.contains(&attribute) => one(attribute, main),
        attribute if OF_A_PLACE.contains(&attribute) => one(attribute, place),
        kw::R1 | kw::R2 | kw::R3 | kw::R4 | kw::OPACITY => one(attribute, main),
        kw::FILL => one(kw::FILLS, main),
        attribute => match attribute.name() {
            "width-mode" => one(kw::LAYOUT_ITEM_H_SIZING, place),
            "height-mode" => one(kw::LAYOUT_ITEM_V_SIZING, place),
            "grow" => one(kw::GROW_TYPE, main),
            "stroke" => one(kw::STROKES, main),
            _ => Value::Nil,
        },
    }
}
