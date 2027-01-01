// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `app.common.types.shape/set-*-color` and `detach-*-color`: writing the colour of a library in a fill, a stroke, a shadow or a grid.

use std::sync::Arc;

use crate::cljs::{Keyword, kw};
use crate::refused::{Refused, Result};
use crate::text::look;
use crate::value::{Fills, Map, Value};

/// What is done to what uses a colour of the library.
#[derive(Clone, Copy)]
pub enum Change<'a> {
    /// It takes the values of this colour.
    Set(&'a Value),
    /// The colour is not in the library any more.
    Detach,
}

/// The names that the same things have in each place.
struct Names {
    set: &'static [(Keyword, Keyword)],
    detach: [Keyword; 2],
}

const FILL: Names = Names {
    set: &[
        (kw::FILL_COLOR, kw::COLOR),
        (kw::FILL_OPACITY, kw::OPACITY),
        (kw::FILL_COLOR_GRADIENT, kw::GRADIENT),
        (kw::FILL_IMAGE, kw::IMAGE),
    ],
    detach: [kw::FILL_COLOR_REF_ID, kw::FILL_COLOR_REF_FILE],
};

const STROKE: Names = Names {
    set: &[
        (kw::STROKE_COLOR, kw::COLOR),
        (kw::STROKE_OPACITY, kw::OPACITY),
        (kw::STROKE_COLOR_GRADIENT, kw::GRADIENT),
        (kw::STROKE_IMAGE, kw::IMAGE),
    ],
    detach: [kw::STROKE_COLOR_REF_ID, kw::STROKE_COLOR_REF_FILE],
};

/// The colour of a shadow and the one of a grid, which cannot be a picture. The one of a grid says its library in `:id` and `:file-id`,
/// and even so these are the names that are taken away.
const INNER: Names = Names {
    set: &[(kw::COLOR, kw::COLOR), (kw::OPACITY, kw::OPACITY), (kw::GRADIENT, kw::GRADIENT)],
    detach: [kw::REF_ID, kw::REF_FILE],
};

impl Names {
    /// The map with the change, and without any nil if a colour is set.
    fn apply(&self, map: &Map, change: Change) -> Value {
        let mut map = map.clone();
        match change {
            Change::Detach => self.detach.iter().for_each(|key| map.remove(&(*key).into())),
            Change::Set(color) => {
                for (to, from) in self.set {
                    map.insert((*to).into(), color.get(*from));
                }
                let empty: Vec<Value> = map.iter().filter(|(_, value)| value.is_nil()).map(|(key, _)| key.clone()).collect();
                empty.iter().for_each(|key| map.remove(key));
            }
        }
        Value::Map(Arc::new(map))
    }
}

/// `set-fill-color` and `detach-fill-color`.
pub fn fill(fills: &Value, at: usize, change: Change) -> Result<Value> {
    match (fills, change) {
        (Value::Fills(fills), Change::Set(_)) => {
            // `get` does not know `Fills`, so there the colour is written over nothing: the fill loses the link with the library.
            let mut plain = fills.to_plain().items().unwrap_or_default().to_vec();
            plain[at] = FILL.apply(&Map::default(), change);
            Ok(Value::Fills(Arc::new(Fills::from_plain(&Value::vector(plain))?)))
        }
        (Value::List(_), Change::Set(_)) => Err(Refused::new("the fills are a list where no one can be changed")),
        // For the same reason, a fill of `Fills` is never found to be detached.
        _ => at_place(fills, at, |fill| changed(&FILL, fill, change)),
    }
}

/// `set-stroke-color` and `detach-stroke-color`.
pub fn stroke(strokes: &Value, at: usize, change: Change) -> Result<Value> {
    at_place(strokes, at, |stroke| changed(&STROKE, stroke, change))
}

/// `set-shadow-color` and `detach-shadow-color`.
pub fn shadow(shadows: &Value, at: usize, change: Change) -> Result<Value> {
    at_place(shadows, at, |shadow| {
        with(shadow, kw::COLOR, changed(&INNER, look(shadow, kw::COLOR), change)?)
    })
}

/// `set-grid-color` and `detach-grid-color`.
pub fn grid(grids: &Value, at: usize, change: Change) -> Result<Value> {
    at_place(grids, at, |grid| {
        let params = look(grid, kw::PARAMS);
        let params = with(params, kw::COLOR, changed(&INNER, look(params, kw::COLOR), change)?)?;
        with(grid, kw::PARAMS, params)
    })
}

/// `update-in-when`: only a vector has places, and anything else stays as it is.
fn at_place(items: &Value, at: usize, change: impl Fn(&Value) -> Result<Value>) -> Result<Value> {
    let Value::Vector(items) = items else { return Ok(items.clone()) };
    let mut items = items.to_vec();
    items[at] = change(&items[at])?;
    Ok(Value::vector(items))
}

fn changed(names: &Names, value: &Value, change: Change) -> Result<Value> {
    Ok(names.apply(plain_map(value)?, change))
}

fn with(map: &Value, key: Keyword, value: Value) -> Result<Value> {
    let mut map = plain_map(map)?.clone();
    map.set(key, value);
    Ok(Value::Map(Arc::new(map)))
}

fn plain_map(value: &Value) -> Result<&Map> {
    value
        .as_map()
        .ok_or_else(|| Refused::new("what uses a colour of the library is not a map"))
}
