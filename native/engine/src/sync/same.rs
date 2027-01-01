// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Whether an attribute is the same in a main and in a copy, without the noise that moving a layer leaves in its numbers: `attr-equal?`.

use crate::apply::close;
use crate::cljs::{Keyword, Uuid, kw};
use crate::geom::{content_close, number};
use crate::refused::Result;
use crate::value::{Map, Shape, Value};

const PRECISION: f64 = 0.001;
const DRIFTING: [Keyword; 5] = [kw::X, kw::Y, kw::WIDTH, kw::HEIGHT, kw::SELRECT];

pub fn same(attribute: Keyword, main: &Shape, copy: &Shape) -> Result<bool> {
    let (one, other) = (main.get(attribute), copy.get(attribute));
    if one == other {
        return Ok(true);
    }
    Ok(match attribute {
        kw::POINTS => count(&one) == count(&other) && close(attribute, &one, &other, PRECISION),
        kw::TRANSFORM | kw::TRANSFORM_INVERSE => match (one.as_matrix(), other.as_matrix()) {
            (Some(one), Some(other)) => one.close(&other),
            _ => false,
        },
        kw::CONTENT if [kw::PATH, kw::BOOL].map(Some).contains(&main.kind()) => content_close(&one, &other)?,
        kw::POSITION_DATA => count(&one) == count(&other) && texts(&one).iter().zip(texts(&other)).all(|(a, b)| close_text(a, b)),
        kw::CONSTRAINTS_H => constraint(copy, one, kw::LEFT) == constraint(copy, other, kw::LEFT),
        kw::CONSTRAINTS_V => constraint(copy, one, kw::TOP) == constraint(copy, other, kw::TOP),
        _ if DRIFTING.contains(&attribute) => close(attribute, &one, &other, PRECISION),
        _ => false,
    })
}

fn count(value: &Value) -> usize {
    texts(value).len()
}

fn texts(value: &Value) -> &[Value] {
    value.items().unwrap_or_default()
}

/// `close-map?`.
fn close_text(one: &Value, other: &Value) -> bool {
    let (Some(one), Some(other)) = (one.as_map(), other.as_map()) else {
        return one == other;
    };
    let same = |(key, a): &(Value, Value)| match (a, other.find(key)) {
        (Value::Number(a), Some(Value::Number(b))) => number::close(*a, *b),
        (a, Some(b)) => a == b,
        (_, None) => false,
    };
    Map::len(one) == other.len() && one.iter().all(same)
}

/// `default-constraints-h` and `default-constraints-v`: nothing is the one of the place of the layer.
fn constraint(copy: &Shape, value: Value, side: Keyword) -> Value {
    if value.truthy() {
        value
    } else if copy.parent_id() == Some(Uuid::ZERO) {
        Value::Nil
    } else if copy.parent_id() == copy.frame_id() {
        side.into()
    } else {
        kw::SCALE.into()
    }
}
