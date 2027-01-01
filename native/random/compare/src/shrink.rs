// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Small maps of the type of the big ones, which transit cannot say.

use std::sync::Arc;

use penpot_sync_engine::value::Value;

/// The same without the keys that begin with `zz-`.
pub fn shrink(value: &Value) -> Value {
    let all = |items: &[Value]| Arc::new(items.iter().map(shrink).collect());
    match value {
        Value::Map(map) => {
            let mut small = (**map).clone();
            for (key, value) in map.iter() {
                if key.as_keyword().is_some_and(|key| key.name().starts_with("zz-")) {
                    small.remove(key);
                } else {
                    small.insert(key.clone(), shrink(value));
                }
            }
            Value::Map(Arc::new(small))
        }
        Value::Vector(items) => Value::Vector(all(items)),
        Value::List(items) => Value::List(all(items)),
        Value::Shape(shape) => Value::Shape(Arc::new(
            shape.attributes().into_iter().map(|(key, value)| (key, shrink(&value))).collect(),
        )),
        value => value.clone(),
    }
}
