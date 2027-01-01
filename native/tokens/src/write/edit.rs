// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Small changes of a layer, that say whether they changed something.

use penpot_sync_engine::cljs::Keyword;
use penpot_sync_engine::value::{Map, Shape, Value};

/// Nil takes the attribute away.
pub fn put(shape: &mut Shape, key: Keyword, value: Value) -> bool {
    if shape.get(key) == value {
        return false;
    }
    if value.is_nil() {
        shape.remove(key);
    } else {
        shape.set(key, value);
    }
    true
}

/// The entries of a map, or none when there is no map.
pub fn map_of(value: &Value) -> Map {
    value.as_map().cloned().unwrap_or_default()
}

pub fn from_map(map: Map) -> Value {
    Value::Map(std::sync::Arc::new(map))
}
