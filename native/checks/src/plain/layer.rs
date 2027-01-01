// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What is asked of a layer all the time.

use std::sync::Arc;

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::model::{Objects, tree};
use penpot_sync_engine::value::{Map, Rect, Shape, Value};

pub const WIDTH: Keyword = kw::WIDTH;
pub const HEIGHT: Keyword = kw::HEIGHT;

pub fn is_frame(shape: &Shape) -> bool {
    shape.kind() == Some(kw::FRAME)
}

pub fn is_text(shape: &Shape) -> bool {
    shape.kind() == Some(kw::TEXT)
}

/// `:selrect`.
pub fn selrect(shape: &Shape) -> Option<Rect> {
    shape.selrect()
}

/// `:width` or `:height` of a box.
pub fn side(rect: &Rect, axis: Keyword) -> f64 {
    if axis == WIDTH { rect.width } else { rect.height }
}

/// The same of the box of a layer. One without a box counts as 0, as a nil does in a sum of JavaScript.
pub fn frame_side(shape: Option<&Shape>, axis: Keyword) -> f64 {
    shape.and_then(selrect).map_or(0.0, |rect| side(&rect, axis))
}

/// `:applied-tokens`.
pub fn tokens(shape: &Shape) -> Option<Arc<Map>> {
    match shape.get(kw::APPLIED_TOKENS) {
        Value::Map(map) => Some(map),
        _ => None,
    }
}

pub fn token(shape: &Shape, attribute: Keyword) -> Value {
    shape.get(kw::APPLIED_TOKENS).get(attribute)
}

/// Whether there is a token for the attribute, also when it is a nil.
pub fn has_token(shape: &Shape, attribute: Keyword) -> bool {
    tokens(shape).is_some_and(|tokens| tokens.find(&attribute.into()).is_some())
}

pub fn near(a: f64, b: f64, least: f64) -> bool {
    (a - b).abs() < least
}

pub fn turned(shape: &Shape) -> bool {
    shape.get(kw::ROTATION).as_number().is_some_and(|rotation| rotation != 0.0)
}

/// Whether the layer, or something around it, is hidden.
pub fn unseen(objects: &Objects, id: Uuid) -> bool {
    tree::with_parents(objects, id).any(|shape| shape.has(kw::HIDDEN))
}

/// How the size of a side is given: `:fix` when nothing is said.
pub fn sizing(shape: &Shape, axis: Keyword) -> Value {
    let found = shape.get(if axis == WIDTH {
        kw::LAYOUT_ITEM_H_SIZING
    } else {
        kw::LAYOUT_ITEM_V_SIZING
    });
    if found.truthy() { found } else { kw::FIX.into() }
}
