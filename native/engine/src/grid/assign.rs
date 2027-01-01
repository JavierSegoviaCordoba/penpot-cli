// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `assign-cells`: each layer of a grid has its cell, and there are more columns or rows when they are not enough.

use rustc_hash::FxHashSet;

use super::cells::{Area, Cells, shapes};
use super::tracks::{Track, add, tracks};
use crate::cljs::{Uuid, kw};
use crate::component::is_absolute;
use crate::model::Objects;
use crate::refused::{Refused, Result};
use crate::value::{Map, Shape, Value};

pub fn assign(grid: &mut Shape, objects: &Objects) -> Result<()> {
    let absolute = |id: &Uuid| objects.get(*id).is_some_and(|shape| is_absolute(shape));
    let by_rows = grid.get(kw::LAYOUT_GRID_DIR).as_keyword() == Some(kw::ROW);
    let mut cells = Cells::of(grid)?;

    // `check-deassigned-cells`.
    let inside: FxHashSet<Uuid> = grid.children().iter().copied().filter(|id| !absolute(id)).collect();
    cells.keep_shapes(|shape| shape.as_uuid().is_some_and(|id| inside.contains(&id)));
    let order = cells.sorted(by_rows)?;
    reassign_positions(&mut cells, &order)?;
    position_auto(&mut cells, &order)?;

    let with_cell: FxHashSet<Uuid> = cells.iter().flat_map(|(_, cell)| shapes(cell)).filter_map(Value::as_uuid).collect();
    let without: Vec<Uuid> = grid
        .children()
        .iter()
        .copied()
        .filter(|id| !with_cell.contains(id) && !absolute(id))
        .collect();
    if !without.is_empty() {
        add_tracks(grid, &mut cells, without.len(), by_rows)?;
        if cells.overlap()? {
            return Err(Refused::new("two cells of a grid are in the same place"));
        }
        let free: Vec<Value> = cells.sorted(by_rows)?.into_iter().filter(|id| is_free(&cells, id)).collect();
        for (id, shape) in free.iter().zip(without) {
            cells.change(id, |cell| {
                cell.set(kw::SHAPES, Value::vector(vec![shape.into()]));
                cell.set(kw::POSITION, kw::AUTO);
            });
        }
    }
    grid.set(kw::LAYOUT_GRID_CELLS, cells.into_value());
    Ok(())
}

fn is_free(cells: &Cells, id: &Value) -> bool {
    cells.get(id).is_some_and(|cell| shapes(cell).is_empty())
}

/// As many as the layers that do not fit need, and at least one of each.
fn add_tracks(grid: &mut Shape, cells: &mut Cells, needed: usize, by_rows: bool) -> Result<()> {
    for track in [Track::Column, Track::Row] {
        if tracks(grid, track)?.is_empty() {
            add(grid, cells, track)?;
        }
    }
    let free = cells.iter().filter(|(_, cell)| shapes(cell).is_empty()).count();
    let (track, across) = if by_rows {
        (Track::Column, Track::Row)
    } else {
        (Track::Row, Track::Column)
    };
    let more = needed.saturating_sub(free).div_ceil(tracks(grid, across)?.len());
    (0..more).try_for_each(|_| add(grid, cells, track))
}

fn position(cell: &Map) -> Option<crate::cljs::Keyword> {
    cell.get(kw::POSITION).as_keyword()
}

/// `reassign-positions`: after a cell that was placed by hand, or is empty, the other ones are by hand too.
fn reassign_positions(cells: &mut Cells, order: &[Value]) -> Result<()> {
    let mut auto = true;
    for id in order {
        let Some(cell) = cells.get(id) else { continue };
        let (empty, single) = (shapes(cell).is_empty(), Area::of(cell)?.is_single());
        let (is_auto, is_manual) = (position(cell) == Some(kw::AUTO), position(cell) == Some(kw::MANUAL));
        let to_manual = (!single && is_auto) || (!empty && !auto && is_auto);
        if to_manual {
            cells.change(id, |cell| cell.set(kw::POSITION, kw::MANUAL));
        }
        auto = auto && !(to_manual || empty || is_manual);
    }
    Ok(())
}

/// `position-auto-shapes`: the layers of the cells that are not placed by hand fill them from the first one.
fn position_auto(cells: &mut Cells, order: &[Value]) -> Result<()> {
    let mut autos = Vec::new();
    for id in order {
        let Some(cell) = cells.get(id) else { continue };
        if position(cell) == Some(kw::AUTO) && Area::of(cell)?.is_single() {
            autos.push((id, shapes(cell).to_vec()));
        }
    }
    let mut all = autos.iter().flat_map(|(_, shapes)| shapes.clone()).collect::<Vec<_>>().into_iter();
    for (id, _) in &autos {
        let shape = all.next().into_iter().collect();
        cells.change(id, |cell| cell.set(kw::SHAPES, Value::vector(shape)));
    }
    Ok(())
}
