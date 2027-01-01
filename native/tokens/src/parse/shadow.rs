// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `parse-sd-token-shadow-value`: the shadows of a token, one after another.

use penpot_sync_engine::cljs::Keyword;
use penpot_sync_engine::value::Value;

use super::{Error, INVALID, MISSING, Parsed, colour, has_references, number};
use crate::js::Js;
use crate::unknown::Unknown;

const PARTS: [&str; 6] = ["offset-x", "offset-y", "blur", "spread", "color", "inset"];

fn or(parsed: Parsed, error: Error) -> Parsed {
    if parsed.errors.is_empty() { parsed } else { Parsed::error(error) }
}

fn part(key: &str, value: &Js) -> Result<Parsed, Unknown> {
    if matches!(value, Js::Number(n) if n.is_nan()) {
        return Err(Unknown::Token("the maths of a shadow give something that is not a number".into()));
    }
    Ok(match key {
        "blur" => match number::general(value) {
            parsed if parsed.value.as_number().is_some_and(|n| n >= 0.0) => parsed,
            _ => Parsed::error("error.style-dictionary/invalid-token-value-shadow-blur"),
        },
        "spread" => or(number::general(value), "error.style-dictionary/invalid-token-value-shadow-spread"),
        "color" => colour(value),
        "inset" => match value {
            Js::Bool(inset) => Parsed::of(*inset),
            _ if has_references(value) => Parsed::error(MISSING),
            _ => Parsed::error("error.style-dictionary/invalid-token-value-shadow-type"),
        },
        _ => number::general(value),
    })
}

/// What is not in the token is looked at too, and is an error but for `inset`.
fn one(shadow: &Js, errors: &mut Vec<Error>) -> Result<Value, Unknown> {
    let entries: &[(String, Js)] = match shadow {
        Js::Object(entries) => entries,
        Js::Null => &[],
        _ => return Err(Unknown::All("has a shadow without parts".into())),
    };
    let absent = |key: &str| if key == "inset" { Js::Bool(false) } else { Js::Null };
    let mut parts = Vec::new();
    for key in PARTS {
        let value = entries
            .iter()
            .find(|(k, _)| *k == key)
            .map_or_else(|| absent(key), |(_, value)| value.clone());
        let parsed = part(key, &value)?;
        errors.extend(&parsed.errors);
        if parsed.errors.is_empty() {
            parts.push((Keyword::new(key), parsed.value));
        }
    }
    Ok(Value::map(parts))
}

pub fn parse(value: &Js) -> Result<Parsed, Unknown> {
    Ok(match value {
        Js::Text(_) if has_references(value) => Parsed::error(MISSING),
        Js::Text(_) => Parsed::error("error.style-dictionary/invalid-token-value-shadow"),
        Js::List(shadows) => {
            let mut errors = Vec::new();
            let shadows = shadows.iter().map(|shadow| one(shadow, &mut errors)).collect::<Result<_, _>>()?;
            if errors.is_empty() {
                Parsed::of(Value::vector(shadows))
            } else {
                Parsed {
                    errors,
                    ..Parsed::of(Value::Nil)
                }
            }
        }
        Js::Null => Parsed::error("error.token/empty-input"),
        _ => Parsed::error(INVALID),
    })
}
