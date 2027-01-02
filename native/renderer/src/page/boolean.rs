// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The lines of a boolean, that the page of Penpot asks its renderer for: `calculate-bool` of `app.render-wasm.api`.

use anyhow::{Result, bail};
use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::model::{Objects, tree};
use penpot_sync_engine::value::{Shape, Value};

use super::bytes::Bytes;
use super::codes;
use super::stage::Stage;

const CLOSE: u8 = 4;
const SEGMENT_SIZE: usize = 28;

impl Stage<'_> {
    /// The `:content` of a boolean made of the layers that `page` has in it. The page that the renderer has is not touched.
    pub fn boolean(&mut self, page: &Objects, boolean: &Shape) -> Result<Value> {
        let inside = boolean.children().iter().flat_map(|child| tree::with_children_ids(page, *child));
        let inside: Vec<Uuid> = inside.filter(|id| page.contains(*id)).collect();
        // The lines of the letters need the font, and this renderer may not have it.
        if inside.iter().any(|id| page.get(*id).is_some_and(|layer| layer.kind() == Some(kw::TEXT))) {
            bail!("a boolean with a text inside has to be drawn again");
        }
        self.renderer().call("start_temp_objects", &[])?;
        let lines = self.lines(page, boolean, &inside);
        self.renderer().call("end_temp_objects", &[])?;
        lines
    }

    fn lines(&mut self, page: &Objects, boolean: &Shape, inside: &[Uuid]) -> Result<Value> {
        self.renderer().call("init_shapes_pool", &[inside.len() as f64])?;
        self.put(page, inside)?;
        let mut ids = Bytes::default();
        for child in boolean.children().iter().rev() {
            ids.id(*child);
        }
        self.renderer().give(&ids.0)?;
        let kind = codes::BOOL.of(&boolean.get(kw::BOOL_TYPE));
        let at = self.renderer().call("calculate_bool", &[kind.into()])?;
        let count = self.renderer().read_count(at)?;
        let mut lines = self.renderer().read(at + 4.0, count * SEGMENT_SIZE)?.to_vec();
        lines.as_chunks_mut::<SEGMENT_SIZE>().0.iter_mut().for_each(without_rest);
        self.renderer().call("free_bytes", &[])?;
        Ok(Value::Path(lines.into()))
    }
}

/// What means nothing is left by the renderer as it was in its memory: the two bytes after the ones of the kind, and the places of a close.
fn without_rest(segment: &mut [u8; SEGMENT_SIZE]) {
    let from = if segment[0] == CLOSE { 4 } else { SEGMENT_SIZE };
    segment[2..4].fill(0);
    segment[from..].fill(0);
}
