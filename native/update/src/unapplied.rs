// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A layer that gets another value by hand does not say any more that a token gives it: `generate-unapply-tokens` of
//! `app.common.logic.shapes`. Penpot does it also when nobody touches the layer, as here.

use std::sync::Arc;

use penpot_sync_engine::cljs::{Keyword, kw};
use penpot_sync_engine::value::{Shape, Value};

/// `shape-attr->token-attrs`, for what this program gives to a layer.
const TOKENS: [(Keyword, &[Keyword]); 10] = [
    (kw::FILLS, &[kw::FILL]),
    (
        kw::STROKES,
        &[
            kw::STROKE_COLOR,
            kw::STROKE_WIDTH_TOP,
            kw::STROKE_WIDTH_RIGHT,
            kw::STROKE_WIDTH_BOTTOM,
            kw::STROKE_WIDTH_LEFT,
        ],
    ),
    (kw::LAYOUT_PADDING, &[kw::P1, kw::P2, kw::P3, kw::P4]),
    (kw::LAYOUT_ITEM_MARGIN, &[kw::M1, kw::M2, kw::M3, kw::M4]),
    (kw::R1, &[kw::R1]),
    (kw::R2, &[kw::R2]),
    (kw::R3, &[kw::R3]),
    (kw::R4, &[kw::R4]),
    (kw::OPACITY, &[kw::OPACITY]),
    (kw::SHADOW, &[kw::SHADOW]),
];

/// Only the first fill and the first line can have a token.
fn is_later_item(key: Keyword, before: &Value, after: &Value) -> bool {
    let first = |value: &Value| value.items().and_then(|items| items.first().cloned());
    [kw::FILLS, kw::STROKES].contains(&key) && first(before) == first(after)
}

/// Only the tokens that the layer had before count, and they go also when `after` says the same one.
pub fn unapply(before: &Shape, after: &mut Shape) {
    let had = before.get(kw::APPLIED_TOKENS);
    for (key, tokens) in TOKENS {
        let (was, is) = (before.get(key), after.get(key));
        if was == is || is_later_item(key, &was, &is) || tokens.iter().all(|token| had.get(*token).is_nil()) {
            continue;
        }
        if let Value::Map(mut applied) = after.get(kw::APPLIED_TOKENS) {
            tokens.iter().for_each(|token| Arc::make_mut(&mut applied).remove(&(*token).into()));
            after.set(kw::APPLIED_TOKENS, Value::Map(applied));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer(opacity: f64, fill: &str, token: &str) -> Shape {
        let fills = Value::vector(vec![fill.into()]);
        let tokens = Value::map([(kw::OPACITY, Value::from(token)), (kw::FILL, token.into())]);
        let attributes = [(kw::OPACITY, opacity.into()), (kw::FILLS, fills), (kw::APPLIED_TOKENS, tokens)];
        attributes.into_iter().collect()
    }

    #[test]
    fn what_changes_loses_its_token_and_the_rest_does_not() {
        let mut after = layer(0.5, "red", "other");
        unapply(&layer(1.0, "red", "one"), &mut after);
        let tokens = after.get(kw::APPLIED_TOKENS);
        assert!(tokens.get(kw::OPACITY).is_nil());
        assert_eq!(tokens.get(kw::FILL).as_text(), Some("other"));
    }
}
