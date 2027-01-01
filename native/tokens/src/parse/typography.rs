// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `parse-composite-typography-value`: every part of a text style, and the height of the line from the size of the letters.

use penpot_sync_engine::cljs::Keyword;
use penpot_sync_engine::value::Value;

use super::{INVALID, MISSING, Parsed, has_references, number, plain};
use crate::js::Js;
use crate::unknown::Unknown;

const PARTS: [&str; 6] = [
    "font-size",
    "font-family",
    "font-weight",
    "letter-spacing",
    "text-case",
    "text-decoration",
];

fn line_height(value: &Js, size: Option<f64>) -> Result<Parsed, Unknown> {
    if has_references(value) {
        return Ok(Parsed::error(MISSING));
    }
    let Some(size) = size else {
        return Ok(Parsed::error("error.style-dictionary/composite-line-height-needs-font-size"));
    };
    let height = match number::read(value) {
        Some((n, Some("%"))) => n / 100.0,
        Some((n, Some(_))) => n / size,
        Some((n, None)) => n,
        None => return Ok(Parsed::error(INVALID)),
    };
    if height.is_finite() {
        Ok(Parsed::of(height))
    } else {
        Err(Unknown::Token("the height of its lines is divided by a size of 0".into()))
    }
}

pub fn parse(value: &Js) -> Result<Parsed, Unknown> {
    let Js::Object(entries) = value else {
        return Ok(Parsed::error(if has_references(value) {
            MISSING
        } else {
            "error.style-dictionary/invalid-token-value-typography"
        }));
    };
    let (mut parts, mut errors) = (Vec::new(), Vec::new());
    for (key, value) in entries.iter().filter(|(key, _)| key != "line-height") {
        if !PARTS.contains(&key.as_str()) {
            return Err(Unknown::Token(format!("a text style has \"{key}\", that is not known")));
        }
        let parsed = super::parse(key, value)?;
        errors.extend(&parsed.errors);
        if parsed.errors.is_empty() {
            parts.push((Keyword::new(key), if parsed.value.is_nil() { plain(value) } else { parsed.value }));
        }
    }
    let size = parts
        .iter()
        .find(|(key, _)| key.name() == "font-size")
        .and_then(|(_, size)| size.as_number());
    if let Some((key, value)) = entries.iter().find(|(key, _)| key == "line-height")
        && !matches!(value, Js::Null | Js::Bool(false))
    {
        let parsed = line_height(value, size)?;
        errors.extend(&parsed.errors);
        if parsed.errors.is_empty() {
            parts.push((Keyword::new(key), parsed.value));
        }
    }
    Ok(if errors.is_empty() {
        Parsed::of(Value::map(parts))
    } else {
        Parsed {
            errors,
            ..Parsed::of(Value::Nil)
        }
    })
}
