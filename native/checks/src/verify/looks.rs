// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The colours, the lines and the shadows that are not the ones of their tokens. The letters need the fonts that are known, and nobody gives them
//! in an update: they are not looked at.

use penpot_sync_engine::cljs::{Keyword, kw};
use penpot_sync_engine::refused::{Refused, Result};
use penpot_sync_engine::value::{Shape, Value};

use super::Tokens;
use crate::plain::{is_text, key_order, maps_of, nodes, text, tokens as applied};

/// Less than this is the same number.
const NEAR: f64 = 0.051;

/// A number, also one written in a text with `px` or nothing after it.
fn number(value: &Value) -> Option<f64> {
    if let Some(number) = value.as_number() {
        return Some(number);
    }
    let written = value.as_text()?;
    let digits = written.strip_suffix("px").unwrap_or(written);
    let plain = digits.strip_prefix('-').unwrap_or(digits);
    if plain.is_empty() || !plain.bytes().all(|byte| byte.is_ascii_digit() || byte == b'.') {
        return None;
    }
    // As parseFloat: until the second point.
    let end = plain.match_indices('.').nth(1).map_or(plain.len(), |(at, _)| at);
    let number: f64 = plain[..end].parse().unwrap_or(f64::NAN);
    Some(if digits.starts_with('-') { -number } else { number })
}

fn written(value: &Value) -> Option<String> {
    match value {
        Value::Nil => None,
        Value::Keyword(keyword) => Some(keyword.name().to_lowercase()),
        other => Some(text(other).to_lowercase()),
    }
}

fn close(one: &Value, other: &Value) -> bool {
    match (number(one), number(other)) {
        (Some(one), Some(other)) => (one - other).abs() < NEAR,
        _ => written(one) == written(other),
    }
}

fn or_one(value: Value) -> Value {
    if value.truthy() { value } else { 1.0.into() }
}

/// What is not a colour cannot be painted wrong.
fn painted(tokens: &Tokens, value: &Value, color: &Value, opacity: Value) -> bool {
    let paint = tokens.paint(value);
    paint.is_none_or(|paint| close(&paint.color.as_str().into(), color) && close(&paint.opacity.into(), &or_one(opacity)))
}

fn first(list: &Value) -> Value {
    maps_of(list).into_iter().next().unwrap_or_default()
}

fn filled(tokens: &Tokens, value: &Value, shape: &Value) -> bool {
    let fill = first(&shape.get(kw::FILLS));
    painted(tokens, value, &fill.get(kw::FILL_COLOR), fill.get(kw::FILL_OPACITY))
}

fn is_filled(tokens: &Tokens, value: &Value, shape: &Shape) -> bool {
    if !is_text(shape) {
        let fill = Value::map([(kw::FILLS, shape.get(kw::FILLS))]);
        return filled(tokens, value, &fill);
    }
    let words = nodes(&shape.get(kw::CONTENT))
        .into_iter()
        .filter(|node| node.get(kw::TEXT).as_text().is_some());
    words.into_iter().all(|word| filled(tokens, value, &word))
}

/// The colour of a shadow is not looked at, as the program in ClojureScript does not.
fn is_shaded(value: &Value, shape: &Shape) -> Result<bool> {
    let Some(wanted) = value.items() else {
        return Err(Refused::new("the value of a token of a shadow is not a list"));
    };
    let shadows = maps_of(&shape.get(kw::SHADOW));
    let same = |(want, has): (&Value, &Value)| {
        let inset = want.get(Keyword::new("inset")) == true.into();
        let style = Keyword::new(if inset { "inner-shadow" } else { "drop-shadow" });
        let blur = match want.get(kw::BLUR) {
            Value::Number(blur) => blur.max(0.0).into(),
            other => other,
        };
        let same = |name: &str| close(&want.get(Keyword::new(name)), &has.get(Keyword::new(name)));
        close(&style.into(), &has.get(Keyword::new("style")))
            && ["offset-x", "offset-y", "spread"].into_iter().all(same)
            && close(&blur, &has.get(kw::BLUR))
    };
    Ok(wanted.len() == shadows.len() && wanted.iter().zip(&shadows).all(same))
}

pub fn odd(shape: &Shape, tokens: &Tokens) -> Result<Vec<(Keyword, String)>> {
    let mut found = Vec::new();
    for (attribute, name) in applied(shape).map(|applied| key_order(&applied)).unwrap_or_default() {
        let value = tokens.value(&name);
        let stroke = || first(&shape.get(kw::STROKES));
        let right = value.is_nil()
            || match attribute {
                kw::FILL => is_filled(tokens, &value, shape),
                kw::STROKE_COLOR => painted(tokens, &value, &stroke().get(kw::STROKE_COLOR), stroke().get(kw::STROKE_OPACITY)),
                kw::STROKE_WIDTH => close(&value, &stroke().get(kw::STROKE_WIDTH)),
                kw::SHADOW => is_shaded(&value, shape)?,
                _ => true,
            };
        if !right {
            found.push((attribute, format!("not the one of its token {}", text(&name))));
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_written_in_a_text_are_numbers() {
        assert!(close(&"12px".into(), &12.05.into()));
        assert!(!close(&12.0.into(), &12.06.into()));
        assert!(close(&"#FF0000".into(), &"#ff0000".into()));
        assert!(!close(&"1em".into(), &1.0.into()));
        assert_eq!(number(&"1.2.3".into()), Some(1.2));
    }
}
