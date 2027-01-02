// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Columns and rows of a grid that go away, change or go to another place.

use super::assign::assign;
use super::cells::{Area, Cells};
use super::tracks::{Track, add, set_tracks, tracks};
use crate::cljs::{kw, next_cell_id};
use crate::model::Objects;
use crate::refused::{Refused, Result};
use crate::value::{Map, Shape, Value};

/// `add-grid-row` and `add-grid-column`
pub fn add_track(grid: &mut Shape, track: Track, index: Option<usize>, value: Value) -> Result<()> {
    let mut cells = Cells::of(grid)?;
    add(grid, &mut cells, track, index, value)?;
    grid.set(kw::LAYOUT_GRID_CELLS, cells.into_value());
    Ok(())
}

/// What `change-layout-track` does to one of them.
pub fn change_track(grid: &mut Shape, track: Track, index: usize, given: &Map) -> Result<()> {
    let mut all = tracks(grid, track)?;
    let Some(Value::Map(one)) = all.get(index) else {
        return Err(missing());
    };
    let mut one = one.as_ref().clone();
    given.iter().for_each(|(key, value)| one.insert(key.clone(), value.clone()));
    all[index] = Value::Map(one.into());
    set_tracks(grid, track, all);
    Ok(())
}

/// `remove-grid-row` and `remove-grid-column`
pub fn remove_track(grid: &mut Shape, track: Track, index: usize, objects: &Objects) -> Result<()> {
    let mut all = tracks(grid, track)?;
    if index >= all.len() {
        return Err(missing());
    }
    all.remove(index);
    let (number, (place, span)) = (index as f64 + 1.0, track.attributes());
    let mut cells = Cells::default();
    for (id, cell) in Cells::of(grid)?.walk()? {
        let (from, long) = track.side(&Area::of(cell)?);
        if from == number && long == 1.0 {
            continue;
        }
        let mut cell = cell.clone();
        if number >= from && number < from + long || from == number {
            cell.set(span, long - 1.0);
        } else if number < from {
            cell.set(place, from - 1.0);
        }
        cells.0.insert(id.clone(), Value::Map(cell.into()));
    }
    set_tracks(grid, track, all);
    grid.set(kw::LAYOUT_GRID_CELLS, cells.into_value());
    assign(grid, objects)
}

/// `reorder-grid-row` and `reorder-grid-column`
pub fn move_track(grid: &mut Shape, track: Track, from: usize, to: usize, with_content: bool) -> Result<()> {
    let mut all = tracks(grid, track)?;
    if from >= all.len() || to >= all.len() {
        return Err(missing());
    }
    let (from_number, to_number) = (from as f64 + 1.0, if to < from { to as f64 + 2.0 } else { to as f64 + 1.0 });
    let with_content = with_content && from_number != to_number;
    let mut cells = Cells::of(grid)?;
    if with_content {
        cut_around(&mut cells, track, from as f64 + 1.0)?;
        cut_after(&mut cells, track, to as f64 + 1.0)?;
    }
    // It goes after the one of `to`, counted before it leaves its place.
    let moved = all[from].clone();
    all.insert(to + 1, moved);
    all.remove(if to < from { from + 1 } else { from });
    set_tracks(grid, track, all);
    if with_content {
        let (place, _) = track.attributes();
        cells.change_all(|cell| {
            let Some(at) = cell.get(place).as_number() else { return };
            let now = if at == from_number {
                to_number
            } else if at >= to_number && at < from_number {
                at + 1.0
            } else if at > from_number && at <= to_number {
                at - 1.0
            } else {
                return;
            };
            cell.set(place, now);
        });
    }
    grid.set(kw::LAYOUT_GRID_CELLS, cells.into_value());
    Ok(())
}

fn missing() -> Refused {
    Refused::new("a grid has not so many columns or rows")
}

/// The cells that take this column or row and more, with where they start and where they end.
fn across(cells: &Cells, track: Track, number: f64) -> Result<Vec<(Map, f64, f64)>> {
    let mut found = Vec::new();
    for (_, cell) in cells.walk()? {
        let (from, long) = track.side(&Area::of(cell)?);
        if long > 1.0 && number >= from && number < from + long {
            found.push((cell.clone(), from, from + long - 1.0));
        }
    }
    Ok(found)
}

/// A piece of a cell without its layers.
fn piece(cell: &Map, track: Track, from: f64, long: f64) -> Map {
    let (place, span) = track.attributes();
    let mut piece = cell.clone();
    piece.set(kw::ID, next_cell_id());
    piece.set(kw::SHAPES, Value::vector(Vec::new()));
    piece.set(place, from);
    piece.set(span, long);
    piece.remove(&kw::AREA_NAME.into());
    if cell.get(kw::POSITION).as_keyword() == Some(kw::AREA) {
        piece.set(kw::POSITION, kw::MANUAL);
    }
    piece
}

fn shorter(cell: &Map, track: Track, long: f64) -> Map {
    let mut cell = cell.clone();
    cell.set(track.attributes().1, long);
    cell
}

/// `remove-cell-areas`: no cell goes over the borders of this column or row.
fn cut_around(cells: &mut Cells, track: Track, number: f64) -> Result<()> {
    for (cell, from, last) in across(cells, track, number)? {
        if from == number {
            cells.put(shorter(&cell, track, 1.0));
            cells.put(piece(&cell, track, from + 1.0, last - from));
            continue;
        }
        cells.put(shorter(&cell, track, number - from));
        cells.put(piece(&cell, track, number, 1.0));
        if number < last {
            cells.put(piece(&cell, track, number + 1.0, last - number));
        }
    }
    Ok(())
}

/// `remove-cell-areas-after`: no cell goes over the last border of this column or row.
fn cut_after(cells: &mut Cells, track: Track, number: f64) -> Result<()> {
    for (cell, from, last) in across(cells, track, number)? {
        if number < last {
            cells.put(shorter(&cell, track, number - from + 1.0));
            cells.put(piece(&cell, track, number + 1.0, last - number));
        }
    }
    Ok(())
}
