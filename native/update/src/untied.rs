// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.
//! The tokens that a layer loses when somebody writes the values that they give: `generate-unapply-tokens`.

use penpot_sync_engine::cljs::{Keyword, kw};
use penpot_sync_engine::refused::Result;
use penpot_sync_engine::text::get_diff_attrs;
use penpot_sync_engine::value::{Shape, Value};

fn key(name: &str) -> Keyword {
    Keyword::new(name)
}

/// `typography-keys`
const TYPOGRAPHY: [&str; 8] = [
    "font-family",
    "font-size",
    "font-weight",
    "letter-spacing",
    "line-height",
    "text-case",
    "text-decoration",
    "typography",
];

/// `shape-attr->token-attrs`. `sides`: the sides of a padding or a margin that somebody said, or none.
fn tokens_of(attribute: Keyword, sides: &[Keyword]) -> Vec<Keyword> {
    let all = |names: &[&str]| names.iter().map(|name| key(name)).collect::<Vec<_>>();
    match attribute.name() {
        "fills" => all(&["fill"]),
        "strokes" => all(&[
            "stroke-width-top",
            "stroke-width-right",
            "stroke-width-bottom",
            "stroke-width-left",
            "stroke-color",
        ]),
        "layout-padding" if sides.is_empty() => all(&["p1", "p2", "p3", "p4"]),
        "layout-item-margin" if sides.is_empty() => all(&["m1", "m2", "m3", "m4"]),
        "layout-padding" | "layout-item-margin" => sides.to_vec(),
        "text-transform" => all(&["text-case", "typography"]),
        "font-size" | "letter-spacing" | "font-family" | "line-height" | "text-decoration" | "font-weight" => {
            vec![attribute, key("typography")]
        }
        "r1" | "r2" | "r3" | "r4" | "shadow" | "width" | "height" | "opacity" | "rotation" | "x" | "y" => vec![attribute],
        "layout-item-min-w" | "layout-item-max-w" | "layout-item-min-h" | "layout-item-max-h" => vec![attribute],
        _ => Vec::new(),
    }
}

/// `text-changed-attrs`
fn tokens_of_text(before: &Shape, after: &Shape) -> Result<Vec<Keyword>> {
    let mut changed = get_diff_attrs(&before.get(kw::CONTENT), &after.get(kw::CONTENT))?;
    let style = |attribute: &Keyword| matches!(attribute.name(), "typography-ref-id" | "typography-ref-file");
    if changed.iter().any(style) {
        changed.extend(TYPOGRAPHY.map(key));
    }
    let weight = before.get(key("applied-tokens")).get(key("font-weight"));
    if weight.truthy() && changed.iter().any(|attribute| attribute.name() == "font-id") {
        changed.push(key("font-weight"));
    }
    Ok(changed.into_iter().flat_map(|attribute| tokens_of(attribute, &[])).collect())
}

/// What a layer has in `:applied-tokens` after some of its attributes changed, or none when it loses nothing.
pub fn without_tokens(before: &Shape, after: &Shape, changed: &[Keyword], sides: &[Keyword]) -> Result<Option<Value>> {
    let Value::Map(names) = after.get(key("applied-tokens")) else {
        return Ok(None);
    };
    let had = before.get(key("applied-tokens"));
    let mut left = names.as_ref().clone();
    for attribute in changed {
        // A token is only of the first fill, or of the first line.
        let first = |layer: &Shape| layer.get(*attribute).items().and_then(|items| items.first().cloned());
        if matches!(*attribute, kw::FILLS | kw::STROKES) && first(before) == first(after) {
            continue;
        }
        let tokens = if *attribute == kw::CONTENT && before.kind() == Some(kw::TEXT) {
            tokens_of_text(before, after)?
        } else {
            tokens_of(*attribute, sides)
        };
        if tokens.iter().any(|token| !had.get(*token).is_nil()) {
            tokens.iter().for_each(|token| left.remove(&(*token).into()));
        }
    }
    Ok((left.len() != names.len()).then(|| Value::Map(left.into())))
}
