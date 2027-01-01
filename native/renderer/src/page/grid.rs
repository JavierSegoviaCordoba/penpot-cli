// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The tracks and the cells of a grid, as `set-grid-layout` of `app.render-wasm.api` gives them.

use anyhow::Result;
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::value::{Shape, Value};

use super::attributes::number;
use super::batch::{gaps, padding};
use super::bytes::Bytes;
use super::codes;
use crate::renderer::Renderer;

/// The grid of the layer that the renderer is using.
pub fn give(renderer: &mut Renderer, layer: &Shape) -> Result<()> {
    let code = |codes: &codes::Codes, key: Keyword| f64::from(codes.of(&layer.get(key)));
    let [row_gap, column_gap] = gaps(layer);
    let [top, right, bottom, left] = padding(layer);
    let data = [
        code(&codes::GRID_DIRECTION, kw::LAYOUT_GRID_DIR),
        row_gap,
        column_gap,
        code(&codes::ALIGN_ITEMS, kw::LAYOUT_ALIGN_ITEMS),
        code(&codes::ALIGN_CONTENT, kw::LAYOUT_ALIGN_CONTENT),
        code(&codes::JUSTIFY_ITEMS, kw::LAYOUT_JUSTIFY_ITEMS),
        code(&codes::JUSTIFY_CONTENT, kw::LAYOUT_JUSTIFY_CONTENT),
        top,
        right,
        bottom,
        left,
    ];
    renderer.call("set_grid_layout_data", &data)?;
    give_list(renderer, "set_grid_rows", tracks(&layer.get(kw::LAYOUT_GRID_ROWS)))?;
    give_list(renderer, "set_grid_columns", tracks(&layer.get(kw::LAYOUT_GRID_COLUMNS)))?;
    give_list(renderer, "set_grid_cells", cells(&layer.get(kw::LAYOUT_GRID_CELLS)))
}

/// An empty list is a call without bytes.
fn give_list(renderer: &mut Renderer, name: &str, list: Bytes) -> Result<()> {
    if !list.0.is_empty() {
        renderer.give(&list.0)?;
    }
    renderer.call(name, &[]).map(drop)
}

fn tracks(tracks: &Value) -> Bytes {
    let mut out = Bytes::default();
    for track in tracks.items().unwrap_or_default() {
        out.u8(codes::TRACK.of(&track.get(kw::TYPE)))
            .zeros(3)
            .f32(number(&track.get(Keyword::new("value"))));
    }
    out
}

fn cells(cells: &Value) -> Bytes {
    let mut out = Bytes::default();
    let Some(cells) = cells.as_map() else { return out };
    for (_, cell) in cells.walk().unwrap_or_else(|| cells.iter().collect()) {
        for place in [kw::ROW, kw::ROW_SPAN, kw::COLUMN, kw::COLUMN_SPAN] {
            out.i32(number(&cell.get(place)) as i32);
        }
        let inside = cell.get(kw::SHAPES).items().and_then(|shapes| shapes.first()?.as_uuid());
        out.u8(codes::ALIGN_SELF.of(&cell.get(Keyword::new("align-self"))))
            .u8(codes::JUSTIFY_SELF.of(&cell.get(Keyword::new("justify-self"))))
            .zeros(2)
            .id(inside.unwrap_or(Uuid::ZERO));
    }
    out
}
