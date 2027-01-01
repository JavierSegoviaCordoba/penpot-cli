// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Values that look the same are the same: two decimals, and a zero, a no and nothing are one thing.

use penpot_sync_engine::cljs::js;
use penpot_sync_engine::value::{Map, Value};

pub fn tidy(value: &Value) -> Value {
    match value {
        Value::Number(number) => (js::round(100.0 * number) / 100.0).into(),
        Value::Map(map) => {
            let entries = map.walk().unwrap_or_else(|| map.iter().collect());
            let tidied = entries.into_iter().map(|(key, value)| (key.clone(), tidy(value)));
            Value::Map(
                tidied
                    .filter(|(_, value)| value.truthy() && *value != Value::from(0.0))
                    .collect::<Map>()
                    .into(),
            )
        }
        Value::Vector(items) | Value::List(items) => Value::vector(items.iter().map(tidy).collect()),
        Value::Bool(false) => Value::Nil,
        other => other.clone(),
    }
}

/// The same, and something empty is nothing.
pub fn blank(value: &Value) -> Value {
    match tidy(value) {
        Value::Map(map) if map.is_empty() => Value::Nil,
        Value::Vector(items) if items.is_empty() => Value::Nil,
        Value::Number(0.0) => Value::Nil,
        other => other,
    }
}
