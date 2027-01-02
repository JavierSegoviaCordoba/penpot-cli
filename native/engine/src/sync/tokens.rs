// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The tokens that a main uses go to its copies, by the groups that nobody touched: `generate-update-tokens`.

use std::sync::Arc;

use super::builder::Changes;
use crate::cljs::{Keyword, kw};
use crate::component::{all_synced, sync_group, touched};
use crate::model::{Action, Operation};
use crate::refused::Result;
use crate::value::{Shape, Value};

/// `shape-attr->token-attrs`, for the attributes that go to the copies.
pub fn tokens_of(attribute: Keyword) -> &'static [Keyword] {
    match attribute {
        kw::FILLS => &[kw::FILL],
        kw::STROKES => &[
            kw::STROKE_COLOR,
            kw::STROKE_WIDTH_TOP,
            kw::STROKE_WIDTH_RIGHT,
            kw::STROKE_WIDTH_BOTTOM,
            kw::STROKE_WIDTH_LEFT,
        ],
        kw::LAYOUT_PADDING => &[kw::P1, kw::P2, kw::P3, kw::P4],
        kw::LAYOUT_ITEM_MARGIN => &[kw::M1, kw::M2, kw::M3, kw::M4],
        kw::FONT_SIZE => &[kw::FONT_SIZE, kw::TYPOGRAPHY],
        kw::LETTER_SPACING => &[kw::LETTER_SPACING, kw::TYPOGRAPHY],
        kw::FONT_FAMILY => &[kw::FONT_FAMILY, kw::TYPOGRAPHY],
        kw::LINE_HEIGHT => &[kw::LINE_HEIGHT, kw::TYPOGRAPHY],
        kw::FONT_WEIGHT => &[kw::FONT_WEIGHT, kw::TYPOGRAPHY],
        kw::R1 => &[kw::R1],
        kw::R2 => &[kw::R2],
        kw::R3 => &[kw::R3],
        kw::R4 => &[kw::R4],
        kw::SHADOW => &[kw::SHADOW],
        kw::WIDTH => &[kw::WIDTH],
        kw::HEIGHT => &[kw::HEIGHT],
        kw::LAYOUT_ITEM_MIN_W => &[kw::LAYOUT_ITEM_MIN_W],
        kw::LAYOUT_ITEM_MAX_W => &[kw::LAYOUT_ITEM_MAX_W],
        kw::LAYOUT_ITEM_MIN_H => &[kw::LAYOUT_ITEM_MIN_H],
        kw::LAYOUT_ITEM_MAX_H => &[kw::LAYOUT_ITEM_MAX_H],
        kw::OPACITY => &[kw::OPACITY],
        kw::ROTATION => &[kw::ROTATION],
        kw::X => &[kw::X],
        kw::Y => &[kw::Y],
        _ => &[],
    }
}

/// The ones whose group is not touched in the copy.
fn allowed(copy: &Shape, main: &Shape, groups: &Value) -> Vec<Keyword> {
    let free = |attribute: &&Keyword| {
        let group = sync_group(main.kind(), **attribute).or_else(|| sync_group(copy.kind(), **attribute));
        !group.is_some_and(|group| touched(groups, group))
    };
    let mut tokens: Vec<Keyword> = all_synced()
        .iter()
        .filter(free)
        .flat_map(|attribute| tokens_of(*attribute))
        .copied()
        .collect();
    tokens.sort_unstable();
    tokens.dedup();
    tokens
}

/// `update-tokens`.
pub fn update_tokens(changes: &mut Changes, copy: &Shape, main: &Shape, groups: &Value) -> Result<()> {
    put_tokens(changes, copy, main, allowed(copy, main, groups))
}

/// `update-tokens`: only these ones go from a layer to the other.
pub fn put_tokens(changes: &mut Changes, copy: &Shape, main: &Shape, tokens: Vec<Keyword>) -> Result<()> {
    let (of_main, of_copy) = (main.get(kw::APPLIED_TOKENS), copy.get(kw::APPLIED_TOKENS));
    if of_main == of_copy {
        return Ok(());
    }
    let of_copy = match of_copy {
        Value::Map(tokens) => tokens,
        _ => Arc::default(),
    };
    let mut updated = of_copy.clone();
    for token in tokens {
        let wanted = of_main.get(token);
        if &wanted == of_copy.get(token) {
            continue;
        }
        match wanted {
            Value::Nil => Arc::make_mut(&mut updated).remove(&token.into()),
            wanted => Arc::make_mut(&mut updated).set(token, wanted),
        }
    }
    if updated == of_copy {
        return Ok(());
    }
    let id = copy.id();
    let set = |tokens| vec![Operation::untouched(kw::APPLIED_TOKENS, Value::Map(tokens))];
    changes.redo(Action::Modify {
        id,
        operations: set(updated),
    });
    changes.undo(Action::Modify {
        id,
        operations: set(of_copy),
    });
    changes.apply()
}
