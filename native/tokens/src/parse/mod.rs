// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `process-sd-tokens` of frontend/src/app/main/data/style_dictionary.cljs (Penpot 2.20.0): from the values that Style Dictionary gives to the ones
//! that Penpot writes in a layer.

mod number;
mod shadow;
mod text;
mod typography;
pub mod weight;

use penpot_sync_engine::value::Value;

use crate::color::Color;
use crate::js::Js;
use crate::unknown::Unknown;

/// The names of the errors of Penpot, without their `:`.
pub type Error = &'static str;

pub const MISSING: Error = "error.style-dictionary/missing-reference";
pub const INVALID: Error = "error.style-dictionary/invalid-token-value";

/// What Penpot knows of a value: as its maps, where there is either a value or errors.
#[derive(Clone, Debug)]
pub struct Parsed {
    pub value: Value,
    pub unit: Option<&'static str>,
    pub errors: Vec<Error>,
    pub warning: Option<&'static str>,
}

impl Parsed {
    fn of(value: impl Into<Value>) -> Self {
        Self {
            value: value.into(),
            unit: None,
            errors: Vec::new(),
            warning: None,
        }
    }

    fn error(error: Error) -> Self {
        Self {
            errors: vec![error],
            ..Self::of(Value::Nil)
        }
    }
}

/// `(seq (cto/find-token-value-references value))`: what is between braces, also when it is nothing.
fn has_references(value: &Js) -> bool {
    value
        .as_text()
        .is_some_and(|text| text.find('{').is_some_and(|from| text[from..].contains('}')))
}

fn colour(value: &Js) -> Parsed {
    if let Js::Text(text) = value
        && let Some(color) = Color::read_valid(text)
    {
        return Parsed {
            unit: Some(color.format.name()),
            ..Parsed::of(text.as_str())
        };
    }
    Parsed::error(if has_references(value) { MISSING } else { "error.token/invalid-color" })
}

/// A value as the plain data of a file.
fn plain(value: &Js) -> Value {
    match value {
        Js::Null => Value::Nil,
        Js::Bool(b) => Value::Bool(*b),
        Js::Number(n) => Value::Number(*n),
        Js::Text(text) => Value::text(text),
        Js::List(items) => Value::vector(items.iter().map(plain).collect()),
        Js::Object(entries) => Value::map(
            entries
                .iter()
                .map(|(key, value)| (penpot_sync_engine::cljs::Keyword::new(key), plain(value))),
        ),
    }
}

/// `kind` is the type that the token has in the file.
pub fn parse(kind: &str, value: &Js) -> Result<Parsed, Unknown> {
    if matches!(value, Js::Number(n) if n.is_nan()) {
        return Err(Unknown::Token("its maths give something that is not a number".into()));
    }
    Ok(match kind {
        "font-size" => number::general(value),
        "font-family" => text::family(value),
        "font-weight" => text::weight(value),
        "letter-spacing" => number::letter_spacing(value),
        "text-case" => text::case(value)?,
        "text-decoration" => text::decoration(value)?,
        "typography" => typography::parse(value)?,
        "shadow" => shadow::parse(value)?,
        "color" => colour(value),
        "opacity" => number::opacity(value),
        "stroke-width" => number::stroke_width(value),
        "number" => number::number(value),
        _ => number::general(value),
    })
}
