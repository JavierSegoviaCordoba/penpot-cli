// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Numbers that are not the ones of their tokens.

use penpot_sync_engine::cljs::{Keyword, js, kw};
use penpot_sync_engine::value::{Shape, Value};

use super::Tokens;
use crate::plain::{HEIGHT, WIDTH, key_order, number, selrect, side, sizing, text, tokens as applied};

/// What the layer has where the token is.
fn has(shape: &Shape, attribute: Keyword) -> Option<f64> {
    if attribute == WIDTH || attribute == HEIGHT {
        return (sizing(shape, attribute) == kw::FIX.into())
            .then(|| selrect(shape))
            .flatten()
            .map(|rect| side(&rect, attribute));
    }
    let inside = |key: Keyword| shape.get(key).get(attribute).as_number();
    match attribute {
        kw::P1 | kw::P2 | kw::P3 | kw::P4 => inside(kw::LAYOUT_PADDING),
        kw::M1 | kw::M2 | kw::M3 | kw::M4 => inside(kw::LAYOUT_ITEM_MARGIN),
        kw::ROW_GAP | kw::COLUMN_GAP => inside(kw::LAYOUT_GAP),
        kw::R1 | kw::R2 | kw::R3 | kw::R4 => shape.get(attribute).as_number(),
        _ => None,
    }
}

fn tidied(value: f64) -> String {
    number(js::round(100.0 * value) / 100.0)
}

pub fn odd(shape: &Shape, tokens: &Tokens) -> Vec<(Keyword, String)> {
    let applied = applied(shape).map(|applied| key_order(&applied)).unwrap_or_default();
    let one = |(attribute, name): &(Keyword, Value)| {
        let (value, has) = (tokens.value(name).as_number()?, has(shape, *attribute)?);
        let what = || format!("{}, its token {} is {}", tidied(has), text(name), tidied(value));
        ((value - has).abs() > 0.5).then(|| (*attribute, what()))
    };
    applied.iter().filter_map(one).collect()
}
