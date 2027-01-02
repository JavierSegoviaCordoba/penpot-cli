// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The cells of a grid without their ids. Penpot makes some cells that go away at once, so the ids of the other ones cannot be known from a record.

use std::sync::Arc;

use penpot_sync_engine::cljs::{Keyword, kw};
use penpot_sync_engine::value::{Map, Shape, Value};

/// A layer whose cells, if it has some, are a list by their place. Two in the same place go as they were made.
pub fn in_order(layer: &Arc<Shape>) -> Arc<Shape> {
    let Value::Map(cells) = layer.get(kw::LAYOUT_GRID_CELLS) else {
        return layer.clone();
    };
    let mut cells: Vec<(Value, Map)> = cells.iter().filter_map(|(id, cell)| Some((id.clone(), cell.as_map()?.clone()))).collect();
    let place =
        |cell: &Map| [kw::ROW, kw::COLUMN, kw::ROW_SPAN, kw::COLUMN_SPAN].map(|key: Keyword| cell.get(key).as_number().unwrap_or_default() as i64);
    cells.sort_by_key(|(id, cell)| (place(cell), id.as_uuid().map(|id| id.to_string())));
    let cells = cells.into_iter().map(|(id, mut cell)| {
        // One that is not under its own id keeps it, and so it is different.
        if *cell.get(kw::ID) == id {
            cell.remove(&kw::ID.into());
        }
        Value::Map(cell.into())
    });
    let mut layer = layer.as_ref().clone();
    layer.set(kw::LAYOUT_GRID_CELLS, Value::vector(cells.collect()));
    Arc::new(layer)
}
