// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The cells of a grid, `:layout-grid-cells`: a map of cells by their id, in the order of ClojureScript.

use std::sync::Arc;

use crate::cljs::{Keyword, kw};
use crate::refused::{Refused, Result};
use crate::value::{Map, Shape, Value};

#[derive(Clone, Debug, Default)]
pub struct Cells(pub Map);

/// The place of a cell, from 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub column: f64,
    pub row: f64,
    pub column_span: f64,
    pub row_span: f64,
}

impl Area {
    pub fn of(cell: &Map) -> Result<Self> {
        let number = |key: Keyword| cell.get(key).as_number().filter(|number| number.is_finite());
        let area = || {
            Some(Self {
                column: number(kw::COLUMN)?,
                row: number(kw::ROW)?,
                column_span: number(kw::COLUMN_SPAN)?,
                row_span: number(kw::ROW_SPAN)?,
            })
        };
        area().ok_or_else(|| Refused::new("a cell of a grid has no place"))
    }

    pub fn is_single(&self) -> bool {
        self.column_span == 1.0 && self.row_span == 1.0
    }

    /// `intersects?`.
    fn meets(&self, other: &Self) -> bool {
        !(other.column + other.column_span <= self.column
            || other.row + other.row_span <= self.row
            || other.column >= self.column + self.column_span
            || other.row >= self.row + self.row_span)
    }
}

/// The layers of a cell.
pub fn shapes(cell: &Map) -> &[Value] {
    cell.get(kw::SHAPES).items().unwrap_or_default()
}

impl Cells {
    pub fn of(shape: &Shape) -> Result<Self> {
        let cells = match shape.get(kw::LAYOUT_GRID_CELLS) {
            Value::Nil => Map::default(),
            Value::Map(cells) => cells.as_ref().clone(),
            _ => return Err(Refused::new("the cells of a grid are not a map")),
        };
        if cells.iter().all(|(_, cell)| cell.as_map().is_some()) {
            Ok(Self(cells))
        } else {
            Err(Refused::new("a cell of a grid is not a map"))
        }
    }

    pub fn into_value(self) -> Value {
        Value::Map(Arc::new(self.0))
    }

    pub fn iter(&self) -> impl Iterator<Item = (&Value, &Map)> {
        self.0.iter().filter_map(|(id, cell)| Some((id, cell.as_map()?)))
    }

    pub fn get(&self, id: &Value) -> Option<&Map> {
        self.0.find(id)?.as_map()
    }

    pub fn change(&mut self, id: &Value, change: impl FnOnce(&mut Map)) {
        if let Some(Value::Map(cell)) = self.0.find(id).cloned() {
            let mut cell = cell;
            change(Arc::make_mut(&mut cell));
            self.0.insert(id.clone(), Value::Map(cell));
        }
    }

    /// `update-vals`.
    pub fn change_all(&mut self, mut change: impl FnMut(&mut Map)) {
        let ids: Vec<Value> = self.0.iter().map(|(id, _)| id.clone()).collect();
        ids.iter().for_each(|id| self.change(id, &mut change));
    }

    /// Keeps some layers of each cell.
    pub fn keep_shapes(&mut self, keep: impl Fn(&Value) -> bool) {
        self.change_all(|cell| {
            let kept = shapes(cell).iter().filter(|shape| keep(shape)).cloned().collect();
            cell.set(kw::SHAPES, Value::vector(kept));
        });
    }

    /// `cells-seq` with `sort?`: by rows or by columns. Two in the same place stay in the order of the map.
    pub fn sorted(&self, by_rows: bool) -> Result<Vec<Value>> {
        let walked = self.0.walk().ok_or_else(|| Refused::new("a cell of a grid has an id of another kind"))?;
        let mut placed = Vec::with_capacity(walked.len());
        for (id, cell) in walked {
            let cell = cell.as_map().filter(|cell| cell.get(kw::ID) == id);
            let area = Area::of(cell.ok_or_else(|| Refused::new("a cell of a grid is not under its id"))?)?;
            placed.push((if by_rows { [area.row, area.column] } else { [area.column, area.row] }, id.clone()));
        }
        placed.sort_by(|(a, _), (b, _)| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
        Ok(placed.into_iter().map(|(_, id)| id).collect())
    }

    /// `overlapping-cells`: whether there is any.
    pub fn overlap(&self) -> Result<bool> {
        let areas = self.iter().map(|(_, cell)| Area::of(cell)).collect::<Result<Vec<_>>>()?;
        Ok(areas.iter().enumerate().any(|(at, one)| areas[..at].iter().any(|other| one.meets(other))))
    }
}
