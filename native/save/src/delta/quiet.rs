// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Whether a delta says something: `nothing?` and `exact?` of `penpot-cli.history`.

use std::sync::Arc;

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::value::{Map, Shape, Value};
use rustc_hash::FxHashSet;

use super::{Delta, Pair};
use crate::same::{FAR, same};

/// What says where a layer is.
const PLACE: [Keyword; 8] = [
    kw::X,
    kw::Y,
    kw::WIDTH,
    kw::HEIGHT,
    kw::SELRECT,
    kw::POINTS,
    kw::TRANSFORM,
    kw::TRANSFORM_INVERSE,
];
/// How far a place can be and still be the same one, in pixels.
const PLACE_FAR: f64 = 0.01;

/// The names of what a layer or a component has.
pub fn keys(value: &Value) -> Vec<Keyword> {
    match value {
        Value::Shape(shape) => shape.attributes().into_iter().map(|(key, _)| key).collect(),
        Value::Map(map) => map.iter().filter_map(|(key, _)| key.as_keyword()).collect(),
        _ => Vec::new(),
    }
}

/// The keys of two values that are not equal in them, but for the dates.
pub fn changed(one: &Value, other: &Value) -> Vec<Keyword> {
    let mut seen = FxHashSet::default();
    let all = keys(one).into_iter().chain(keys(other)).filter(|key| *key != kw::MODIFIED_AT);
    all.filter(|key| seen.insert(*key) && one.get(*key) != other.get(*key)).collect()
}

/// A value with another thing in one of its keys, or without it.
pub fn with(value: &Value, key: Keyword, new: Value) -> Value {
    fn set(map: &mut Map, key: Keyword, new: Value) {
        match new {
            Value::Nil => map.remove(&key.into()),
            new => map.set(key, new),
        }
    }
    match value {
        Value::Shape(shape) => {
            let mut shape: Shape = shape.as_ref().clone();
            match new {
                Value::Nil => shape.remove(key),
                new => shape.set(key, new),
            }
            Value::Shape(Arc::new(shape))
        }
        Value::Map(map) => {
            let mut map = map.as_ref().clone();
            set(&mut map, key, new);
            Value::Map(Arc::new(map))
        }
        other => other.clone(),
    }
}

/// How far two values of this attribute can be and say the same.
fn far(key: Keyword, pair: &Pair) -> f64 {
    let is_drawing = |value: &Value| matches!(value.get(key), Value::Path(_));
    let of_place = PLACE.contains(&key) || key == kw::POSITION_DATA || (key == kw::CONTENT && (is_drawing(&pair.before) || is_drawing(&pair.after)));
    if of_place { PLACE_FAR } else { FAR }
}

fn says_nothing(pair: &Pair) -> bool {
    let quiet = |key: Keyword| key != kw::PLUGIN_DATA && same(&pair.before.get(key), &pair.after.get(key), far(key, pair));
    stays(pair) && changed(&pair.before, &pair.after).into_iter().all(quiet)
}

fn stays(pair: &Pair) -> bool {
    !pair.before.is_nil() && !pair.after.is_nil()
}

pub fn is_only_a_date(pair: &Pair) -> bool {
    stays(pair) && changed(&pair.before, &pair.after).is_empty()
}

impl Delta {
    /// Whether the two states are the same one but for the dates.
    pub fn is_exact(&self) -> bool {
        self.count() == 0
    }

    /// Whether a write would leave everything as it is. Any number that is not of a place counts: an opacity of 0.080 is not one of 0.075.
    pub fn is_nothing(&self) -> bool {
        let all = |pairs: &[(Uuid, Pair)]| pairs.iter().all(|(_, pair)| says_nothing(pair));
        self.is_of_layers() && self.pages.iter().all(|page| all(&page.layers)) && all(self.components())
    }
}
