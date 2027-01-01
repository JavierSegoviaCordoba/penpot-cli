// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Which layers go in each line: `init-layout-lines` of `app.common.geom.shapes.flex-layout.layout-data`.

use std::sync::Arc;

use super::layout::{Board, Item, Place};
use super::points::{Sides, greatest};
use super::share::{Share, distribute};
use crate::cljs::kw;
use crate::component::has_layout;
use crate::geom::Bounds;
use crate::refused::{Refused, Result};
use crate::value::{Point, Shape};

/// A layer of a layout that is not absolute, with its corners seen from the board.
#[derive(Clone, Debug)]
pub struct Child {
    pub shape: Arc<Shape>,
    pub item: Item,
    pub sides: Sides,
    /// `child-min-width`, `child-max-width`, and the same of the height.
    pub min_width: f64,
    pub max_width: f64,
    pub min_height: f64,
    pub max_height: f64,
    /// What the free space of its line gives to it, along the line.
    pub along: f64,
}

impl Child {
    pub fn new(shape: &Arc<Shape>, bounds: &Bounds) -> Result<Self> {
        let (item, sides) = (Item::of(shape)?, Sides::of(bounds));
        let (min_width, min_height) = least_size(shape, &item, &sides)?;
        Ok(Self {
            shape: shape.clone(),
            min_width,
            max_width: if item.fills_width { item.max_width } else { sides.width },
            min_height,
            max_height: if item.fills_height { item.max_height } else { sides.height },
            along: 0.0,
            item,
            sides,
        })
    }
}

/// `child-min-width` and `child-min-height` of `app.common.geom.shapes.min-size-layout`.
pub fn least_size(shape: &Shape, item: &Item, sides: &Sides) -> Result<(f64, f64)> {
    if (item.fills_width || item.fills_height) && has_layout(shape, kw::GRID) {
        return Err(Refused::new("a board with a grid fills another one, and grids are not worked out"));
    }
    let width = if item.fills_width { item.min_width } else { sides.width };
    let height = if item.fills_height { item.min_height } else { sides.height };
    Ok((width, height))
}

/// A row or a column of layers.
#[derive(Clone, Debug)]
pub struct Line {
    pub children: Vec<Child>,
    pub min_width: f64,
    pub max_width: f64,
    pub min_height: f64,
    pub max_height: f64,
    pub width: f64,
    pub height: f64,
    /// `to-bound-width` in columns and `to-bound-height` in rows: the space from this line to the end of the board.
    pub to_bound: f64,
    /// Where its next layer goes.
    pub start: Point,
    pub gap_row: f64,
    pub gap_column: f64,
    pub margin_x: f64,
    pub margin_y: f64,
}

/// What a layer takes with its margins.
struct Taken {
    min_width: f64,
    max_width: f64,
    min_height: f64,
    max_height: f64,
}

impl Line {
    fn new(child: Child, taken: &Taken) -> Self {
        Self {
            children: vec![child],
            min_width: taken.min_width,
            max_width: taken.max_width,
            min_height: taken.min_height,
            max_height: taken.max_height,
            width: 0.0,
            height: 0.0,
            to_bound: 0.0,
            start: Point::new(0.0, 0.0),
            gap_row: 0.0,
            gap_column: 0.0,
            margin_x: 0.0,
            margin_y: 0.0,
        }
    }

    fn add(&mut self, board: &Board, child: Child, taken: &Taken) {
        let across = if board.is_row() { |a: f64, b: f64| a + b } else { greatest };
        let down = if board.is_column() { |a: f64, b: f64| a + b } else { greatest };
        self.min_width = across(self.min_width, taken.min_width);
        self.max_width = across(self.max_width, taken.max_width);
        self.min_height = down(self.min_height, taken.min_height);
        self.max_height = down(self.max_height, taken.max_height);
        self.children.push(child);
    }

    pub fn count(&self) -> f64 {
        self.children.len() as f64
    }

    /// `add-children-resizes`: how long each layer is along the line.
    pub fn share(&mut self, board: &Board) -> Result<()> {
        let (taken, available) = if board.is_row() {
            (self.min_width, self.width)
        } else if board.is_column() {
            (self.min_height, self.height)
        } else {
            return Ok(());
        };
        let limits = |child: &Child| {
            if board.is_row() {
                (child.min_width, child.max_width)
            } else {
                (child.min_height, child.max_height)
            }
        };
        let share = |(least, most)| Share {
            now: Some(least),
            least,
            most,
        };
        let mut shares: Vec<Share> = self.children.iter().map(limits).map(share).collect();
        distribute(taken, available, &mut shares)?;
        for (child, share) in self.children.iter_mut().zip(shares) {
            child.along = share.now.unwrap_or(share.least);
        }
        Ok(())
    }
}

/// The gaps that are counted to see whether one more layer fits.
fn gaps(board: &Board, gap: f64, count: f64) -> f64 {
    match board.justify {
        Place::Evenly => gap * (count + 2.0),
        Place::Around => gap * (count + 1.0),
        _ => gap * count,
    }
}

/// `auto`: the size of the board is the one of what is inside.
pub fn lines(board: &Board, inside: &Sides, children: Vec<Child>, auto: bool) -> Vec<Line> {
    let wrap = board.wrap && (board.is_column() || !(board.auto_width || auto)) && (board.is_row() || !(board.auto_height || auto));
    let fits = |needed: f64, available: f64| needed < available || (needed - available).abs() <= 0.5;
    let mut lines: Vec<Line> = Vec::new();
    for child in children {
        let (width, height) = (child.item.margin_width(), child.item.margin_height());
        let taken = Taken {
            min_width: width + child.min_width,
            max_width: width + child.max_width,
            min_height: height + child.min_height,
            max_height: height + child.max_height,
        };
        let same = lines.last_mut().filter(|line| {
            let needed_width = line.min_width + taken.min_width + gaps(board, board.gap_column, line.count());
            let needed_height = line.min_height + taken.min_height + gaps(board, board.gap_row, line.count());
            !wrap || (board.is_row() && fits(needed_width, inside.width)) || (board.is_column() && fits(needed_height, inside.height))
        });
        match same {
            Some(line) => line.add(board, child, &taken),
            None => lines.push(Line::new(child, &taken)),
        }
    }
    lines
}
