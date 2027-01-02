// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A layer in a cell that somebody says, which pushes the ones that come after it: `push-into-cell`.

use rustc_hash::FxHashSet;

use super::cells::{Area, Cells, by_rows, shapes};
use crate::cljs::{Uuid, kw};
use crate::refused::Result;
use crate::value::{Map, Shape, Value};

fn is_empty(cell: &Map) -> bool {
    shapes(cell).is_empty()
}

fn empty(cell: &mut Map) {
    cell.set(kw::SHAPES, Value::vector(Vec::new()));
}

/// `get-cells` with `sort?`, as they are now.
pub fn in_order(grid: &Shape, cells: &Cells) -> Result<Vec<Map>> {
    let order = cells.sorted(by_rows(grid))?;
    Ok(order.iter().filter_map(|id| cells.get(id).cloned()).collect())
}

/// `push-into-cell`. When there is no such cell the layers only lose theirs.
pub fn push_into(grid: &mut Shape, layers: &[Uuid], row: f64, column: f64) -> Result<()> {
    let mut cells = Cells::of(grid)?;
    free(&mut cells, layers);
    let mut list = in_order(grid, &cells)?;
    let mut start = None;
    for (at, cell) in list.iter().enumerate() {
        if Area::of(cell)?.has(row, column) {
            start = Some(at);
            break;
        }
    }
    if let Some(start) = start {
        for (at, layer) in (start..list.len()).zip(layers) {
            let id = list[at].get(kw::ID).clone();
            let first = cells.get(&id).and_then(|cell| shapes(cell).first()?.as_uuid());
            if first == Some(*layer) {
                continue;
            }
            free_push(&mut cells, &mut list, at);
            cells.change(&id, |cell| {
                cell.set(kw::POSITION, kw::MANUAL);
                cell.set(kw::SHAPES, Value::vector(vec![(*layer).into()]));
            });
        }
    }
    grid.set(kw::LAYOUT_GRID_CELLS, cells.into_value());
    Ok(())
}

/// `free-cell-shapes`
fn free(cells: &mut Cells, layers: &[Uuid]) {
    let layers: FxHashSet<Uuid> = layers.iter().copied().collect();
    cells.change_all(|cell| {
        if shapes(cell).iter().filter_map(Value::as_uuid).any(|id| layers.contains(&id)) {
            empty(cell);
        }
    });
}

/// `free-cell-push`: what a cell has goes to the next one, and so on until one is free. What the last one has goes away.
pub fn free_push(cells: &mut Cells, list: &mut [Map], index: usize) {
    if is_empty(&list[index]) {
        return;
    }
    let before = list.to_vec();
    for at in index..before.len().saturating_sub(1) {
        let (from, to) = (&before[at], &before[at + 1]);
        let mut cell = to.clone();
        cell.set(kw::SHAPES, from.get(kw::SHAPES).clone());
        cell.set(kw::POSITION, from.get(kw::POSITION).clone());
        cells.put(cell.clone());
        list[at + 1] = cell;
        if is_empty(to) {
            break;
        }
    }
    cells.change(before[index].get(kw::ID), empty);
    empty(&mut list[index]);
    list[index].set(kw::POSITION, kw::AUTO);
}
