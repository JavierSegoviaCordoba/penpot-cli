// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A cell with another place, another size or another way to be placed.

use super::add_track;
use super::assign::assign;
use super::cells::{Area, Cells, new_cell};
use super::pushing::{free_push, in_order};
use super::tracks::{Track, default_track, tracks};
use crate::cljs::{Keyword, kw};
use crate::model::Objects;
use crate::refused::{Refused, Result};
use crate::value::{Map, Shape, Value};

/// `resize-cell-area`: the cell that is in this place gets another one. A place that cannot be changes nothing.
pub fn resize_cell(grid: &mut Shape, row: f64, column: f64, area: Area) -> Result<()> {
    if [area.row, area.column, area.row_span, area.column_span]
        .iter()
        .any(|number| *number < 1.0)
    {
        return Ok(());
    }
    let cells = Cells::of(grid)?;
    let (_, before) = cells.at(row, column)?.ok_or_else(|| Refused::new("a grid has no cell there"))?;
    let old = Area::of(before)?;
    let mut target = before.clone();
    target.set(kw::POSITION, kw::MANUAL);
    area.write(&mut target);
    for (track, needed) in [
        (Track::Column, area.column + area.column_span - 1.0),
        (Track::Row, area.row + area.row_span - 1.0),
    ] {
        for _ in tracks(grid, track)?.len()..needed as usize {
            add_track(grid, track, None, default_track())?;
        }
    }
    let mut cells = Cells::of(grid)?;
    for row in 0..old.row_span as usize {
        for column in 0..old.column_span as usize {
            cells.put(new_cell(&Area::single(old.row + row as f64, old.column + column as f64)));
        }
    }
    let list = in_order(grid, &cells)?;
    let others = list.iter().filter(|cell| cell.get(kw::ID) != target.get(kw::ID));
    let (mut covered, mut cut) = (Vec::new(), Vec::new());
    for cell in others {
        let own = Area::of(cell)?;
        if area.holds(&own) {
            covered.push(cell.get(kw::ID).clone());
        } else if area.meets(&own) {
            cut.push((cell.get(kw::ID).clone(), own));
        }
    }
    let mut now = list.clone();
    for (at, cell) in list.iter().enumerate() {
        if covered.contains(cell.get(kw::ID)) {
            free_push(&mut cells, &mut now, at);
            now.push(cell.clone());
        }
    }
    cells.put(target);
    covered.iter().for_each(|id| cells.0.remove(id));
    for (id, own) in cut {
        let pieces = own.without(&area);
        if let Some(first) = pieces.first() {
            cells.change(&id, |cell| first.write(cell));
        }
        // The first one too, so there are two in that place.
        pieces.iter().for_each(|piece| cells.put(new_cell(piece)));
    }
    grid.set(kw::LAYOUT_GRID_CELLS, cells.into_value());
    Ok(())
}

/// `update-grid-cell-position`, with the place that the cell has from now on.
pub fn place_cell(grid: &mut Shape, before: Area, now: Area, objects: &Objects) -> Result<()> {
    resize_cell(grid, before.row, before.column, now)?;
    assign(grid, objects)
}

/// `update-grid-cells`: a nil takes the value away.
pub fn change_cell(grid: &mut Shape, id: &Value, key: Keyword, value: &Value) -> Result<()> {
    let mut cells = Cells::of(grid)?;
    cells.change(id, |cell| match value {
        Value::Nil => cell.remove(&key.into()),
        value => cell.set(key, value.clone()),
    });
    grid.set(kw::LAYOUT_GRID_CELLS, cells.into_value());
    Ok(())
}

/// `change-cells-mode` of one cell.
pub fn change_mode(grid: &mut Shape, id: &Value, mode: Keyword, objects: &Objects) -> Result<()> {
    let cells = Cells::of(grid)?;
    let Some(cell) = cells.get(id).cloned() else { return Ok(()) };
    let area = Area::of(&cell)?;
    let position = cell.get(kw::POSITION).as_keyword();
    let change = |grid: &mut Shape, mut cells: Cells, change: &dyn Fn(&mut Map)| {
        cells.change(id, |cell| {
            change(cell);
            cell.remove(&kw::AREA_NAME.into());
        });
        grid.set(kw::LAYOUT_GRID_CELLS, cells.into_value());
    };
    if mode == kw::AUTO {
        let is_placed = matches!(position, Some(kw::AREA | kw::MANUAL));
        if is_placed || area.row_span > 1.0 || area.column_span > 1.0 {
            change(grid, cells, &|cell| {
                cell.set(kw::SHAPES, Value::vector(Vec::new()));
                cell.set(kw::POSITION, kw::AUTO);
            });
            resize_cell(grid, area.row, area.column, Area::single(area.row, area.column))?;
            assign(grid, objects)?;
        }
    } else if mode == kw::MANUAL {
        if matches!(position, Some(kw::AREA | kw::AUTO)) {
            change(grid, cells, &|cell| cell.set(kw::POSITION, kw::MANUAL));
            assign(grid, objects)?;
        }
    } else if mode == kw::AREA {
        let (target, of_target) = cells.at(area.row, area.column)?.ok_or_else(|| Refused::new("a grid has no cell there"))?;
        let (target, from) = (target.clone(), Area::of(of_target)?);
        resize_cell(grid, from.row, from.column, area)?;
        assign(grid, objects)?;
        change_cell(grid, &target, kw::POSITION, &kw::AREA.into())?;
    } else {
        return Err(Refused::new("a cell is auto, manual or area"));
    }
    Ok(())
}
