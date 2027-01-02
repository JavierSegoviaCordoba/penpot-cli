// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! How a board with a grid places its layers: `app.common.geom.shapes.grid-layout` and `set-grid-layout-modifiers` of `app.common.geom.modifiers`.

mod cell;
mod content;
mod fraction;
mod lane;
mod span;
#[cfg(test)]
mod tests;
mod track;

use std::sync::Arc;

use super::bounds_map::BoundsMap;
use super::layout::{Board, Item, Place};
use super::points::{Sides, pad};
use crate::cljs::kw;
use crate::geom::{Bounds, Tree, add_modifiers};
use crate::grid::Cells;
use crate::refused::{Refused, Result};
use crate::value::{Map, Point, Shape, Value};

pub use content::content_bounds;
use lane::{Lane, Space, lane};
use track::Side;

/// A layer of a grid with its corners.
pub struct Child<'a> {
    pub shape: &'a Arc<Shape>,
    pub item: Item,
    pub bounds: Bounds,
}

impl<'a> Child<'a> {
    pub fn new(shape: &'a Arc<Shape>, bounds: Bounds) -> Result<Self> {
        Ok(Self {
            shape,
            item: Item::of(shape)?,
            bounds,
        })
    }
}

/// What `calc-layout-data` gives.
pub struct Grid {
    origin: Point,
    /// The board without its paddings.
    inside: Sides,
    columns: Lane,
    rows: Lane,
    /// `shape-cells`: the cell of each layer.
    cells: Map,
}

/// The layers that are in the grid, by their place in the list, with the cells of `shape-cells`.
struct Placed<'a> {
    children: Vec<&'a Child<'a>>,
    cells: Map,
}

impl Placed<'_> {
    fn child(&self, id: &Value) -> Option<&Child<'_>> {
        // The last one, as in a map.
        self.children.iter().rev().copied().find(|child| Value::from(child.shape.id()) == *id)
    }
}

/// `shape->cell`.
fn shape_cells(parent: &Shape) -> Result<Map> {
    let cells = Cells::of(parent)?;
    let mut found = Map::default();
    let walked = cells.0.walk().ok_or_else(|| Refused::new("a cell of a grid has an id of another kind"))?;
    for (_, cell) in walked {
        for shape in cell.get(kw::SHAPES).items().unwrap_or_default() {
            found.insert(shape.clone(), cell.clone());
        }
    }
    Ok(found)
}

impl Grid {
    /// `calc-layout-data`. `auto`: the size of the board is the one of what is inside.
    pub fn of(map: &BoundsMap, parent: &Shape, bounds: &Bounds, children: &[Child], auto: bool) -> Result<Self> {
        let board = Board::of(parent)?;
        let sides = Sides::of(bounds);
        let inside = Sides::of(&pad(bounds, board.paddings));
        let placed = Placed {
            children: children.iter().filter(|child| !crate::component::is_absolute(child.shape)).collect(),
            cells: shape_cells(parent)?,
        };
        let across = Space {
            side: Side::Column,
            size: inside.width,
            gap: board.gap_column,
            auto: board.auto_width || auto,
            place: board.justify,
        };
        let down = Space {
            side: Side::Row,
            size: inside.height,
            gap: board.gap_row,
            auto: board.auto_height || auto,
            place: Place::of(parent, kw::LAYOUT_ALIGN_CONTENT),
        };
        let mut columns = lane(map, parent, &placed, &across)?;
        let mut rows = lane(map, parent, &placed, &down)?;
        let mut origin = inside.origin;
        if let Some(free) = across.before(&columns) {
            origin = origin.plus(sides.across(free));
        }
        if let Some(free) = down.before(&rows) {
            origin = origin.plus(sides.down(free));
        }
        if let Some(around) = across.around(&columns) {
            origin = origin.plus(sides.across(around));
        }
        if let Some(around) = down.around(&rows) {
            origin = origin.plus(sides.down(around));
        }
        columns.start(origin, |length| sides.across(length));
        rows.start(origin, |length| sides.down(length));
        Ok(Self {
            origin,
            inside,
            columns,
            rows,
            cells: placed.cells,
        })
    }

    /// `layout-child-modifiers` for every layer that has a cell.
    pub fn place(&self, tree: &mut Tree, parent: &Shape, bounds: &Bounds, children: &[Child]) -> Result<()> {
        for child in children {
            if let Some(cell) = self.cells.find(&child.shape.id().into()).and_then(Value::as_map) {
                let modifiers = self.child_modifiers(parent, bounds, child, cell)?;
                add_modifiers(tree, child.shape.id(), &modifiers);
            }
        }
        Ok(())
    }
}
