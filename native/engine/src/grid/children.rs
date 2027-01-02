// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The layers of a grid in the order of its cells.

use rustc_hash::FxHashSet;

use super::cells::{Area, Cells, shapes};
use super::pushing::in_order;
use crate::cljs::Uuid;
use crate::refused::Result;
use crate::value::{Shape, Value};

/// `reorder-grid-children`: the last cell goes first, and the layers without one stay in their place.
pub fn in_cell_order(grid: &Shape) -> Result<Vec<Uuid>> {
    let cells = in_order(grid, &Cells::of(grid)?)?;
    let children: FxHashSet<Uuid> = grid.children().iter().copied().collect();
    let mut seen = FxHashSet::default();
    let first = cells.iter().filter_map(|cell| shapes(cell).first().and_then(Value::as_uuid));
    let placed: Vec<Uuid> = first.filter(|id| children.contains(id) && seen.insert(*id)).collect();
    let mut placed = placed.into_iter().rev();
    let next = |id: &Uuid| if seen.contains(id) { placed.next().unwrap_or(*id) } else { *id };
    Ok(grid.children().iter().map(next).collect())
}

/// `get-cell-by-index`: the cell of the layer that has this place among the ones of the grid. The first one is the last of the cells.
pub fn cell_by_index(grid: &Shape, index: usize) -> Result<Option<Area>> {
    let cells = in_order(grid, &Cells::of(grid)?)?;
    let mut with_layer = cells.iter().filter(|cell| !shapes(cell).is_empty()).rev();
    with_layer.nth(index).map(Area::of).transpose()
}
