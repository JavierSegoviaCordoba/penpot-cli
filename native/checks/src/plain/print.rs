// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Values as ClojureScript writes them in a message.

use penpot_sync_engine::cljs::js;
use penpot_sync_engine::value::{Map, Value};

/// How much of a value a message has.
const ROOM: usize = 70;

pub fn number(value: f64) -> String {
    let mut out = String::new();
    js::write_number(value, &mut out);
    out
}

/// `(str value)` of what is not a list or a map.
pub fn text(value: &Value) -> String {
    match value {
        Value::Nil => String::new(),
        Value::Text(text) => text.to_string(),
        Value::Uuid(id) => id.to_string(),
        other => print(other),
    }
}

/// `pr-str`.
pub fn print(value: &Value) -> String {
    match value {
        Value::Nil => "nil".into(),
        Value::Bool(value) => value.to_string(),
        Value::Number(value) if value.is_nan() => "##NaN".into(),
        Value::Number(value) if value.is_infinite() => if *value > 0.0 { "##Inf" } else { "##-Inf" }.into(),
        Value::Number(value) => number(*value),
        Value::Text(text) => quoted(text),
        Value::Keyword(keyword) => format!(":{}", keyword.name()),
        Value::Uuid(id) => format!("#uuid \"{id}\""),
        Value::Vector(items) => format!("[{}]", all(items)),
        Value::List(items) => format!("({})", all(items)),
        Value::Set(items) => format!("#{{{}}}", all(items)),
        Value::Map(map) => format!("{{{}}}", entries(map)),
        Value::Fills(fills) => print(&fills.to_plain()),
        other => format!("{other:?}"),
    }
}

fn all(items: &[Value]) -> String {
    items.iter().map(print).collect::<Vec<_>>().join(" ")
}

fn entries(map: &Map) -> String {
    let entries = map.walk().unwrap_or_else(|| map.iter().collect());
    entries
        .into_iter()
        .map(|(key, value)| format!("{} {}", print(key), print(value)))
        .collect::<Vec<_>>()
        .join(", ")
}

fn quoted(text: &str) -> String {
    let mut out = String::from('"');
    for letter in text.chars() {
        match letter {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

/// A value for a message: not more than `ROOM` letters, counted as JavaScript does. A letter of two halves is never cut.
pub fn brief(value: &Value) -> String {
    let whole = print(value);
    if whole.encode_utf16().count() <= ROOM {
        return whole;
    }
    let mut used = 0;
    let fits = |letter: &char| {
        used += letter.len_utf16();
        used <= ROOM
    };
    whole.chars().take_while(fits).chain("...".chars()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_value_is_cut() {
        assert_eq!(brief(&"John \"Doe\"\n".into()), r#""John \"Doe\"\n""#);
        let cut = brief(&"a".repeat(80).as_str().into());
        assert_eq!(cut, format!("\"{}...", "a".repeat(69)));
    }
}
