// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A layer without what means nothing: the id of a blur, made at random, and what the page of Penpot leaves in the lines of a vector, which is what
//! its renderer had in the memory, another thing each time.

use std::sync::Arc;

use penpot_sync_engine::cljs::{Keyword, kw};
use penpot_sync_engine::value::{Shape, Value};

const SEGMENT: usize = 28;
const CLOSE: u8 = 4;

pub fn meant(layer: Arc<Shape>) -> Arc<Shape> {
    without_random(without_memory(layer))
}

fn without_random(layer: Arc<Shape>) -> Arc<Shape> {
    let blurs = ["blur", "background-blur"].map(Keyword::new);
    if blurs.iter().all(|blur| layer.get(*blur).is_nil()) {
        return layer;
    }
    let mut layer = layer.as_ref().clone();
    for name in blurs {
        if let Value::Map(mut blur) = layer.get(name) {
            Arc::make_mut(&mut blur).remove(&kw::ID.into());
            layer.set(name, Value::Map(blur));
        }
    }
    Arc::new(layer)
}

/// Without the two bytes after the kind of a segment, and the places of a close.
fn without_memory(layer: Arc<Shape>) -> Arc<Shape> {
    let Value::Path(bytes) = layer.get(kw::CONTENT) else { return layer };
    let mut bytes = bytes.to_vec();
    for segment in bytes.chunks_mut(SEGMENT) {
        let end = if segment[0] == CLOSE { segment.len() } else { 4 };
        segment[2..end].fill(0);
    }
    let mut layer = layer.as_ref().clone();
    layer.set(kw::CONTENT, Value::Path(bytes.into()));
    Arc::new(layer)
}
