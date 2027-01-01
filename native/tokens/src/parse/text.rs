// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The values that are words: families, weights, cases and decorations.

use super::{Error, MISSING, Parsed, has_references, weight};
use crate::js::{Js, is_space};
use crate::unknown::Unknown;
use penpot_sync_engine::value::Value;

fn one_of(value: &Js, words: &[&str], invalid: Error) -> Result<Parsed, Unknown> {
    if matches!(value, Js::List(_) | Js::Object(_)) {
        return Err(Unknown::All("has parts where a word is expected".into()));
    }
    let word = value.to_text().trim_matches(is_space).to_lowercase();
    Ok(if words.contains(&word.as_str()) {
        Parsed::of(word.as_str())
    } else {
        Parsed::error(if has_references(value) { MISSING } else { invalid })
    })
}

pub fn case(value: &Js) -> Result<Parsed, Unknown> {
    one_of(
        value,
        &["none", "uppercase", "lowercase", "capitalize"],
        "error.style-dictionary/invalid-token-value-text-case",
    )
}

pub fn decoration(value: &Js) -> Result<Parsed, Unknown> {
    one_of(
        value,
        &["none", "underline", "strike-through"],
        "error.style-dictionary/invalid-token-value-text-decoration",
    )
}

pub fn weight(value: &Js) -> Parsed {
    if weight::read(&value.to_text()).is_some() {
        Parsed::of(super::plain(value))
    } else {
        Parsed::error(if has_references(value) {
            MISSING
        } else {
            "error.style-dictionary/invalid-token-value-font-weight"
        })
    }
}

fn flat<'a>(value: &'a Js, out: &mut Vec<&'a Js>) {
    if let Js::List(items) = value {
        items.iter().for_each(|item| flat(item, out));
    } else {
        out.push(value);
    }
}

/// `flatten` gives nothing of what is not a list: a family that is a text is lost there, and here too.
pub fn family(value: &Js) -> Parsed {
    let mut families = Vec::new();
    if matches!(value, Js::List(_)) {
        flat(value, &mut families);
    }
    if !families.iter().all(|family| matches!(family, Js::Text(_))) {
        return Parsed::error("error.style-dictionary/invalid-token-value-font-family");
    }
    if families.iter().any(|family| has_references(family)) {
        return Parsed::error(MISSING);
    }
    Parsed::of(Value::List(std::sync::Arc::new(families.into_iter().map(super::plain).collect())))
}
