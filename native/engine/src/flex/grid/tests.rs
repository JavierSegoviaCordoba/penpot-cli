// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What a grid gives to each column and where its layers go. `native/random` has the comparison with Penpot.

use std::sync::Arc;

use super::{Child, Grid};
use crate::flex::bounds_map::BoundsMap;
use crate::geom::{Bounds, Modifiers, Tree, bounds_of, transform_bounds};
use crate::model::Objects;
use crate::transit;
use crate::value::{Pool, Shape, Value};

const BOARD: u8 = 1;
const FIRST: u8 = 2;
const WIDE: u8 = 3;

fn id(id: u8) -> String {
    format!("~u00000000-0000-0000-0000-00000000000{id}")
}

fn shape(own: u8, width: u8, more: &str) -> Arc<Shape> {
    let corners = [(0, 0), (width, 0), (width, 20), (0, 20)];
    let corners = corners.map(|(x, y)| format!(r#"["~#point",["^ ","~:x",{x},"~:y",{y}]]"#)).join(",");
    let rect = format!(r#"["~#rect",["^ ","~:x",0,"~:y",0,"~:width",{width},"~:height",20,"~:x1",0,"~:y1",0,"~:x2",{width},"~:y2",20]]"#);
    let text = format!(
        r#"["~#shape",["^ ","~:id","{}","~:points",[{corners}],"~:selrect",{rect},{more}]]"#,
        id(own)
    );
    match transit::read(&text, &mut Pool::default()).unwrap() {
        Value::Shape(shape) => shape,
        other => panic!("not a layer: {other:?}"),
    }
}

fn cell(number: u8, column: u8, row: u8, span: u8, layer: u8) -> String {
    let (own, layer) = (id(number), id(layer));
    format!(r#""{own}",["^ ","~:id","{own}","~:column",{column},"~:row",{row},"~:column-span",{span},"~:row-span",1,"~:shapes",["{layer}"]]"#)
}

/// A column of 30, one as big as what it has and one with the rest, with 10 between them, and two rows. A layer fills the second column and
/// another one the first and the second.
fn board(wide: u8) -> Arc<Shape> {
    let column = |kind: &str, value: u8| format!(r#"["^ ","~:type","~:{kind}","~:value",{value}]"#);
    let columns = [column("fixed", 30), column("auto", 0), column("flex", 1)].join(",");
    let rows = [column("fixed", 10), column("fixed", 10)].join(",");
    let cells = [cell(8, 2, 1, 1, FIRST), cell(9, wide, 2, 2, WIDE)].join(",");
    let gap = r#""~:layout-gap",["^ ","~:column-gap",10,"~:row-gap",0]"#;
    let more = format!(r#""~:layout-grid-columns",[{columns}],"~:layout-grid-rows",[{rows}],"~:layout-grid-cells",["^ ",{cells}],{gap}"#);
    shape(BOARD, 200, &format!(r#""~:type","~:frame","~:layout","~:grid",{more}"#))
}

/// Where both layers are in the end.
fn placed(board: &Shape) -> [Bounds; 2] {
    let fill = r#""~:type","~:rect","~:layout-item-h-sizing","~:fill","~:layout-item-min-w",25"#;
    let layers = [shape(FIRST, 20, fill), shape(WIDE, 90, r#""~:type","~:rect""#)];
    let (objects, mut tree) = (Objects::default(), Tree::default());
    let children = layers.each_ref().map(|layer| Child::new(layer, bounds_of(layer).unwrap()).unwrap());
    let bounds = bounds_of(board).unwrap();
    let grid = Grid::of(&BoundsMap::new(&objects), board, &bounds, &children, false).unwrap();
    grid.place(&mut tree, board, &bounds, &children).unwrap();
    layers.map(|layer| {
        transform_bounds(
            &bounds_of(&layer).unwrap(),
            &tree.get(&layer.id()).cloned().unwrap_or_else(Modifiers::default),
        )
    })
}

fn sides(bounds: &Bounds) -> [f64; 4] {
    [bounds[0].x, bounds[1].x, bounds[0].y, bounds[3].y].map(f64::round)
}

#[test]
fn each_layer_goes_to_its_cell() {
    let [first, wide] = placed(&board(1));
    // The wide one does not fit in 30 and 25, so the second column has 50.
    assert_eq!(sides(&first), [40.0, 90.0, 0.0, 20.0]);
    assert_eq!(sides(&wide), [0.0, 90.0, 10.0, 30.0]);
}

#[test]
fn a_cell_that_goes_out_of_the_grid_moves_nothing() {
    let [first, wide] = placed(&board(3));
    assert_eq!(sides(&first), [40.0, 65.0, 0.0, 20.0]);
    assert_eq!(sides(&wide), [0.0, 90.0, 0.0, 20.0]);
}
