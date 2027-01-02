// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Changes of a grid of two columns and two rows. `native/random` has the comparison with Penpot.

use super::cells::new_cell;
use super::*;
use crate::cljs::{Keyword, Uuid, kw};
use crate::model::Objects;
use crate::value::{Shape, Value};

fn layers() -> [Uuid; 3] {
    [101, 102, 103].map(Uuid::numbered)
}

/// Three layers by rows.
fn grid() -> Shape {
    let (mut grid, mut cells) = (Shape::default(), Cells::default());
    let places = [(1.0, 1.0), (1.0, 2.0), (2.0, 1.0), (2.0, 2.0)];
    for (at, (row, column)) in places.into_iter().enumerate() {
        let mut cell = new_cell(&Area::single(row, column));
        cell.set(kw::SHAPES, Value::vector(layers().get(at).map(|id| (*id).into()).into_iter().collect()));
        cells.put(cell);
    }
    let track = |kind: &str| Value::map([(kw::TYPE, Keyword::new(kind).into())]);
    grid.set(kw::LAYOUT_GRID_DIR, kw::ROW);
    grid.set(kw::LAYOUT_GRID_COLUMNS, Value::vector(vec![track("auto"), track("flex")]));
    grid.set(kw::LAYOUT_GRID_ROWS, Value::vector(vec![track("auto"), track("flex")]));
    grid.set(kw::LAYOUT_GRID_CELLS, cells.into_value());
    grid.set(kw::SHAPES, Value::vector(layers().map(Value::from).to_vec()));
    grid
}

/// The row and the column where each layer starts.
fn places(grid: &Shape) -> [Option<(f64, f64)>; 3] {
    let cells = Cells::of(grid).unwrap();
    layers().map(|layer| {
        let (_, cell) = cells.of_layer(layer).unwrap()?;
        let area = Area::of(cell).unwrap();
        Some((area.row, area.column))
    })
}

#[test]
fn a_layer_pushes_the_ones_after_it() {
    let mut grid = grid();
    push_into(&mut grid, &[layers()[2]], 1.0, 1.0).unwrap();
    assert_eq!(places(&grid), [Some((1.0, 2.0)), Some((2.0, 1.0)), Some((1.0, 1.0))]);
    // The last cell goes first.
    assert_eq!(in_cell_order(&grid).unwrap(), [layers()[1], layers()[0], layers()[2]]);
}

#[test]
fn a_column_takes_its_cells_with_it() {
    let mut moved = grid();
    move_track(&mut moved, Track::Column, 0, 1, true).unwrap();
    assert_eq!(places(&moved), [Some((1.0, 2.0)), Some((1.0, 1.0)), Some((2.0, 2.0))]);
    let kind = |grid: &Shape, at: usize| tracks(grid, Track::Column).unwrap()[at].get(kw::TYPE).as_keyword();
    assert_eq!(kind(&moved, 0), Some(kw::FLEX));

    let mut without = grid();
    remove_track(&mut without, Track::Column, 0, &Objects::default()).unwrap();
    // The two that had no cell any more get one, and there is another column for the last one.
    assert_eq!(places(&without).iter().flatten().count(), 3);
    assert!(remove_track(&mut without, Track::Row, 7, &Objects::default()).is_err());
}

#[test]
fn a_bigger_cell_pushes_what_it_covers() {
    let mut grid = grid();
    let now = Area {
        column_span: 2.0,
        ..Area::single(1.0, 1.0)
    };
    place_cell(&mut grid, Area::single(1.0, 1.0), now, &Objects::default()).unwrap();
    assert_eq!(places(&grid), [Some((1.0, 1.0)), Some((2.0, 1.0)), Some((2.0, 2.0))]);
}

#[test]
fn a_cell_that_is_automatic_again_takes_one_place() {
    let mut grid = grid();
    let id = Cells::of(&grid).unwrap().of_layer(layers()[1]).unwrap().unwrap().0.clone();
    change_mode(&mut grid, &id, kw::MANUAL, &Objects::default()).unwrap();
    assert_eq!(
        Cells::of(&grid).unwrap().get(&id).unwrap().get(kw::POSITION).as_keyword(),
        Some(kw::MANUAL)
    );
    change_cell(&mut grid, &id, kw::AREA_NAME, &Value::text("here")).unwrap();
    change_mode(&mut grid, &id, kw::AUTO, &Objects::default()).unwrap();
    assert!(Cells::of(&grid).unwrap().get(&id).unwrap().get(kw::AREA_NAME).is_nil());
    assert_eq!(places(&grid).iter().flatten().count(), 3);
}
