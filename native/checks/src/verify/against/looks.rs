// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What is painted: the fill, the lines, the shadow.

use penpot_sync_engine::cljs::{Keyword, kw};
use penpot_sync_engine::value::{Shape, Value};

use super::wanted::Wanted;
use super::{Odd, Sides, compared};
use crate::plain::{is_text, pick};

const OF_A_FILL: [Keyword; 4] = [kw::FILL_COLOR, kw::FILL_OPACITY, kw::FILL_IMAGE, kw::FILL_COLOR_GRADIENT];

fn lines(shape: &Shape) -> Value {
    let keys = ["stroke-color", "stroke-opacity", "stroke-width", "stroke-style", "stroke-alignment"];
    pick(&shape.get(kw::STROKES), &keys.map(Keyword::new))
}

fn shades(shape: &Shape) -> Value {
    let keys = ["style", "offset-x", "offset-y", "blur", "spread", "color", "hidden"];
    pick(&shape.get(kw::SHADOW), &keys.map(Keyword::new))
}

fn opacity(shape: &Shape) -> Value {
    match shape.get(kw::OPACITY) {
        Value::Nil => 1.0.into(),
        opacity => opacity,
    }
}

fn blur(shape: &Shape) -> Value {
    let Value::Map(blur) = shape.get(kw::BLUR) else {
        return shape.get(kw::BLUR);
    };
    let mut blur = (*blur).clone();
    blur.remove(&kw::ID.into());
    Value::Map(blur.into())
}

pub fn odd(sides: &Sides, wanted: &Wanted) -> Vec<Odd> {
    let both = |attribute: &str, of: fn(&Shape) -> Value| compared(Keyword::new(attribute), &of(sides.shape), &of(sides.main));
    let unless = |attribute: Keyword| !wanted.is_by_token(attribute);
    let all = [
        (unless(kw::FILL) && !is_text(sides.shape)).then(|| both("fill", |shape| pick(&shape.get(kw::FILLS), &OF_A_FILL))),
        unless(kw::STROKE_COLOR).then(|| both("stroke", lines)),
        Some(both("opacity", opacity)),
        // A whole copy can be turned.
        (!sides.root).then(|| both("rotation", |shape| shape.get(kw::ROTATION))),
        unless(kw::SHADOW).then(|| both("shadow", shades)),
        Some(both("blur", blur)),
    ];
    all.into_iter().flatten().flatten().collect()
}
