// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A value as JSON, for a program that does not read transit.

use penpot_sync_engine::value::Value;
use serde_json::{Map, Value as Json, json};

fn key(key: &Value) -> String {
    match key {
        Value::Keyword(key) => key.name().to_owned(),
        Value::Uuid(id) => id.to_string(),
        other => other.as_text().unwrap_or_default().to_owned(),
    }
}

pub fn plain(value: &Value) -> Json {
    match value {
        Value::Bool(value) => json!(value),
        // As JavaScript says it: one without decimals has no point.
        Value::Number(number) if number.fract() == 0.0 && number.abs() < 1e15 => json!(*number as i64),
        Value::Number(number) => json!(number),
        Value::Text(_) | Value::Keyword(_) | Value::Uuid(_) => json!(key(value)),
        Value::Vector(items) | Value::List(items) | Value::Set(items) => Json::Array(items.iter().map(plain).collect()),
        Value::Map(map) => Json::Object(map.iter().map(|(name, value)| (key(name), plain(value))).collect::<Map<_, _>>()),
        _ => Json::Null,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use penpot_sync_engine::cljs::Keyword;

    #[test]
    fn names_are_texts_and_whole_numbers_have_no_point() {
        let value = Value::map([
            (Keyword::new("kind"), Keyword::new("sizes").into()),
            (Keyword::new("count"), 2.0.into()),
            (Keyword::new("size"), 2.5.into()),
            (Keyword::new("none"), Value::Nil),
        ]);
        assert_eq!(plain(&value), json!({ "kind": "sizes", "count": 2, "size": 2.5, "none": null }));
    }
}
