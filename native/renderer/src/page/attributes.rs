// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Attributes of a layer as JavaScript takes them when it writes them in the memory of the renderer.

use penpot_sync_engine::cljs::Keyword;
use penpot_sync_engine::value::Value;

/// `(get value key other)`: the other one only when there is no such key. A nil that is there is written as zero.
pub fn number_or(value: &Value, key: Keyword, other: f64) -> f64 {
    let found = match value {
        Value::Map(map) => map.find(&Value::Keyword(key)).cloned(),
        Value::Shape(shape) => shape.find(key),
        _ => None,
    };
    found.map_or(other, |found| number(&found))
}

pub fn number(value: &Value) -> f64 {
    match value {
        Value::Number(number) => *number,
        Value::Nil => 0.0,
        Value::Text(text) => text.trim().parse().unwrap_or(f64::NAN),
        _ => f64::NAN,
    }
}

/// `app.common.data/parse-double`: the number that a text begins with.
pub fn parse_float(text: &str) -> Option<f64> {
    let text = text.trim_start();
    let digits = |from: &str| from.bytes().take_while(u8::is_ascii_digit).count();
    let mut end = usize::from(text.starts_with(['+', '-']));
    let whole = digits(&text[end..]);
    end += whole;
    let mut decimals = 0;
    if text[end..].starts_with('.') {
        decimals = digits(&text[end + 1..]);
        end += if whole + decimals > 0 { 1 + decimals } else { 0 };
    }
    if whole + decimals == 0 {
        return None;
    }
    if text[end..].starts_with(['e', 'E']) {
        let sign = usize::from(text[end + 1..].starts_with(['+', '-']));
        let power = digits(&text[end + 1 + sign..]);
        end += if power > 0 { 1 + sign + power } else { 0 };
    }
    text[..end].parse().ok()
}

/// A number, or a text with one. Anything else is `other`.
pub fn number_in(value: &Value, other: f64) -> f64 {
    match value {
        Value::Number(number) => *number,
        Value::Text(text) => parse_float(text).unwrap_or(other),
        _ => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_with_a_number() {
        let cases = [
            ("14", 14.0),
            (" 1.2em", 1.2),
            ("-.5", -0.5),
            ("3.", 3.0),
            ("2e3x", 2000.0),
            ("2ex", 2.0),
            ("+7", 7.0),
        ];
        for (text, number) in cases {
            assert_eq!(parse_float(text), Some(number), "{text}");
        }
        for text in ["", "auto", "-", ".", ".e1", "e3"] {
            assert_eq!(parse_float(text), None, "{text}");
        }
    }
}
