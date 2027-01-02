// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The groups of a layer that another token touches: `get-token-groups` of `app.common.types.container`.

use crate::cljs::{Keyword, kw};
use crate::component::sync_group;
use crate::value::{Shape, Value};

/// `all-keys`. The width of a line goes side by side: `stroke-width` is not one of them.
#[rustfmt::skip]
const KNOWN: [&str; 39] = [
    "x", "y", "r1", "r2", "r3", "r4", "fill", "stroke-color", "width", "height", "layout-item-min-w", "layout-item-max-w", "layout-item-min-h",
    "layout-item-max-h", "row-gap", "column-gap", "p1", "p2", "p3", "p4", "m1", "m2", "m3", "m4", "stroke-width-top", "stroke-width-right",
    "stroke-width-bottom", "stroke-width-left", "line-height", "rotation", "opacity", "shadow", "font-family", "font-size", "font-weight",
    "letter-spacing", "text-case", "text-decoration", "typography",
];

/// `token-attr->shape-attr`
fn attribute_of(token: Keyword) -> Keyword {
    match token.name() {
        "fill" => kw::FILLS,
        "stroke-color" | "stroke-width" | "stroke-width-top" | "stroke-width-right" | "stroke-width-bottom" | "stroke-width-left" => kw::STROKES,
        _ => token,
    }
}

/// `attrs-in-text-content`
fn in_the_letters(token: Keyword) -> bool {
    matches!(
        token.name(),
        "fill" | "font-family" | "font-size" | "font-weight" | "letter-spacing" | "line-height" | "text-case" | "text-decoration" | "typography"
    )
}

pub fn token_groups(shape: &Shape, now: &Value) -> Vec<Keyword> {
    let before = shape.get(kw::APPLIED_TOKENS);
    let names = [&before, now].into_iter().filter_map(Value::as_map).flat_map(|names| names.iter());
    let mut changed: Vec<Keyword> = names.filter_map(|(name, _)| name.as_keyword()).collect();
    changed.sort_unstable();
    changed.dedup();
    changed.retain(|name| KNOWN.contains(&name.name()) && before.get(*name) != now.get(*name));
    let kind = shape.kind();
    let mut groups: Vec<Keyword> = Vec::new();
    for group in changed.iter().filter_map(|name| sync_group(kind, attribute_of(*name))) {
        if !groups.contains(&group) {
            groups.push(group);
        }
    }
    if kind == Some(kw::TEXT) && !groups.is_empty() && changed.iter().any(|name| in_the_letters(*name)) {
        for group in [kw::CONTENT_GROUP, kw::TEXT_CONTENT_ATTRIBUTE] {
            if !groups.contains(&group) {
                groups.push(group);
            }
        }
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    fn given(names: &[&str]) -> Value {
        Value::map(names.iter().map(|name| (Keyword::new(name), Value::from("some.token"))))
    }

    #[test]
    fn a_text_touches_its_letters_too() {
        let mut text = Shape::default();
        text.set(kw::TYPE, kw::TEXT);
        text.set(kw::APPLIED_TOKENS, given(&["opacity"]));
        assert!(token_groups(&text, &given(&["opacity"])).is_empty());
        let groups = token_groups(&text, &given(&["opacity", "fill"]));
        assert_eq!(groups, [kw::FILL_GROUP, kw::CONTENT_GROUP, kw::TEXT_CONTENT_ATTRIBUTE]);
        // What a token cannot be for does not count.
        assert!(token_groups(&text, &given(&["opacity", "stroke-width", "name"])).is_empty());
        // Penpot has no group for a whole style.
        assert!(token_groups(&text, &given(&["opacity", "typography"])).is_empty());
    }
}
