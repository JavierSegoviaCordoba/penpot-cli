// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `src/grid` of the engine: the cells of a grid after some changes. New cells take the ids in order, so only one grid changes at a time.

use std::sync::{Mutex, PoisonError};

use penpot_sync_engine::cljs::{Keyword, Uuid, forget_these_ids, kw, use_these_ids};
use penpot_sync_engine::grid::{
    Area, Cells, Track, add_track, assign, assign_positions, cell_by_index, in_cell_order, move_track, place_cell, push_into, remove_track,
};
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::refused::{Refused, Result};
use penpot_sync_engine::value::{Map, Shape, Value};

static ONE: Mutex<()> = Mutex::new(());

pub fn ask(function: &str, args: &[Value]) -> super::Answer {
    let ("change-grid", [grid, layers, changes]) = (function, args) else {
        return None;
    };
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    forget_these_ids();
    use_these_ids((1..200).map(|at| Uuid::from_u128((0x8000_8000 << 48) + 4096 + at)));
    Some(change_all(grid, layers, changes))
}

pub fn shape(value: &Value) -> Shape {
    let mut shape = Shape::default();
    for (key, value) in value.as_map().expect("a layer").iter() {
        shape.set(key.as_keyword().expect("a name"), value.clone());
    }
    shape
}

fn change_all(grid: &Value, layers: &Value, changes: &Value) -> Result<Value> {
    let mut objects = Objects::default();
    for layer in layers.items().expect("layers") {
        let layer = shape(layer);
        objects.set(layer.id(), layer);
    }
    let mut grid = shape(grid);
    for one in changes.items().expect("changes") {
        change(&mut grid, &objects, one.items().expect("a change"))?;
    }
    let mut answer = Map::default();
    for key in [
        kw::LAYOUT_GRID_CELLS,
        kw::LAYOUT_GRID_ROWS,
        kw::LAYOUT_GRID_COLUMNS,
        kw::SHAPES,
        Keyword::new("found"),
    ] {
        let value = grid.get(key);
        if !value.is_nil() {
            answer.set(key, value);
        }
    }
    Ok(Value::Map(answer.into()))
}

fn change(grid: &mut Shape, objects: &Objects, one: &[Value]) -> Result<()> {
    let number = |at: usize| one[at].as_number().expect("a number");
    let track = || {
        if one[1].as_keyword() == Some(kw::ROW) {
            Track::Row
        } else {
            Track::Column
        }
    };
    match one[0].as_text().expect("a name") {
        "add" => add_track(grid, track(), one[3].as_number().map(|index| index as usize), one[2].clone()),
        "remove" => remove_track(grid, track(), number(2) as usize, objects),
        "move" => move_track(grid, track(), number(2) as usize, number(3) as usize, one[4].truthy()),
        "push" => {
            let layers: Vec<Uuid> = one[1].items().expect("layers").iter().filter_map(Value::as_uuid).collect();
            push_into(grid, &layers, number(2), number(3))
        }
        "place" => {
            let cells = Cells::of(grid)?;
            let all = cells.walk()?;
            let (_, cell) = all.get(number(1) as usize % all.len().max(1)).ok_or_else(|| Refused::new("no cell"))?;
            let now = Area {
                row: number(2),
                column: number(3),
                row_span: number(4),
                column_span: number(5),
            };
            place_cell(grid, Area::of(cell)?, now, objects)
        }
        "assign" => assign(grid, objects),
        "positions" => assign_positions(grid, objects),
        "order" => {
            let order = in_cell_order(grid)?;
            grid.set(kw::SHAPES, Value::vector(order.into_iter().map(Value::from).collect()));
            Ok(())
        }
        "by-index" => {
            let place = cell_by_index(grid, number(1) as usize)?;
            let place = place.map_or([Value::Nil, Value::Nil], |area| [area.row.into(), area.column.into()]);
            grid.set(Keyword::new("found"), Value::vector(place.to_vec()));
            Ok(())
        }
        other => panic!("nobody knows {other}"),
    }
}
