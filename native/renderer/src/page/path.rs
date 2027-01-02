// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The lines of a vector, as `set-shape-path-content` of `app.common.render-wasm.api.props` gives them, for the ones that a boolean is made of: the
//! box of any other one comes from its `:selrect`.

use anyhow::Result;
use penpot_sync_engine::cljs::kw;
use penpot_sync_engine::model::{Objects, tree};
use penpot_sync_engine::value::{Shape, Value};

use crate::renderer::Renderer;

const MOST_BYTES: usize = 256 * 1024;

/// The lines of a layer, if the layout needs them.
pub fn needed(objects: &Objects, layer: &Shape) -> Option<Value> {
    if !matches!(layer.kind(), Some(kw::PATH | kw::BOOL)) {
        return None;
    }
    let in_bool = tree::with_parents(objects, layer.id()).any(|layer| layer.kind() == Some(kw::BOOL));
    Some(layer.get(kw::CONTENT)).filter(|content| in_bool && !content.is_nil())
}

/// The lines of the layer that the renderer is using. Penpot fails too when they are a list: only its bytes know how to be written.
pub fn give(renderer: &mut Renderer, lines: &Value) -> Result<()> {
    let Value::Path(bytes) = lines else {
        anyhow::bail!("the lines of a vector are a list, and Penpot cannot draw them");
    };
    renderer.call("start_shape_path_buffer", &[])?;
    for part in bytes.chunks(MOST_BYTES) {
        renderer.give(part)?;
        renderer.call("set_shape_path_chunk_buffer", &[])?;
    }
    renderer.call("set_shape_path_buffer", &[]).map(drop)
}
