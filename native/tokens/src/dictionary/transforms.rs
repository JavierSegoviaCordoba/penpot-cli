// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The transforms that Penpot asks for, in their order. The ones that only look at names that Penpot never writes (`fontSize`, `lineHeight`, `offsetX`),
//! at the extensions of Tokens Studio or at the description do nothing to its tokens, and they are not here.

use penpot_sync_engine::refused::Result;

use super::{Entry, dimension, math};
use crate::color::{Color, hex_inside_rgba};
use crate::js::{Js, number};

/// `ts/opacity`: `50%` is 0.5.
fn opacity(value: &mut Js) {
    let text = value.to_text();
    if let Some(number) = text.strip_suffix('%').map(number::parse_float).filter(|n| !n.is_nan()) {
        *value = Js::Number(number / 100.0);
    }
}

fn hex_rgba(value: &mut Js) {
    if let Js::Text(text) = value {
        *text = hex_inside_rgba(text);
    }
}

/// `color/css`: what is not a colour stays as it is.
fn colour(value: &mut Js) {
    if let Some(color) = value.as_text().and_then(Color::read) {
        *value = Js::Text(color.to_css());
    }
}

fn each_shadow(value: &mut Js, key: &str, change: impl Fn(&mut Js)) {
    let items = match value {
        Js::List(items) => items.as_mut_slice(),
        one => std::slice::from_mut(one),
    };
    for item in items {
        if let Js::Object(entries) = item {
            entries.iter_mut().filter(|(k, _)| k == key).for_each(|(_, v)| change(v));
        }
    }
}

pub fn transform(entry: &mut Entry) -> Result<()> {
    let value = &mut entry.value;
    math::resolve(&entry.kind, value)?;
    match entry.kind.as_str() {
        // `preprocessors/align-types.js` makes a dimension of these two, and of no other one
        "sizing" | "spacing" => dimension::in_px(value),
        "opacity" => opacity(value),
        "shadow" => {
            each_shadow(value, "blur", dimension::in_px);
            each_shadow(value, "spread", dimension::in_px);
            each_shadow(value, "color", hex_rgba);
        }
        "color" => {
            hex_rgba(value);
            if !entry.referred {
                colour(value);
            }
        }
        _ => {}
    }
    Ok(())
}
