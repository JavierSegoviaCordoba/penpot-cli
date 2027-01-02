// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What each layer of a line moves and grows: `app.common.geom.shapes.flex-layout.modifiers` and `get-child-position` of `positions`.

use super::layout::{Board, Item, Place};
use super::lines::{Child, Line};
use super::points::{Sides, greatest, least};
use crate::geom::{Bounds, Modifiers, Resize, points_center, selrect_of, transform_of};
use crate::refused::{Refused, Result};
use crate::value::{Matrix, Point};

/// The turn of a board, of `calculate-geometry`.
#[derive(Clone, Copy, Debug)]
pub struct Turn {
    transform: Option<Matrix>,
    inverse: Option<Matrix>,
}

impl Turn {
    pub fn of(bounds: &Bounds) -> Result<Self> {
        let center = points_center(bounds);
        let selrect = selrect_of(bounds, center).ok_or_else(|| Refused::new("a board with a layout has a size that is not a number"))?;
        let transform = transform_of(bounds, center, &selrect);
        let inverse = transform.and_then(|transform| transform.inverse());
        Ok(Self { transform, inverse })
    }

    /// `resize-modifiers`.
    pub fn resize(&self, origin: Point, x: f64, y: f64) -> Result<Modifiers> {
        Modifiers::default().with_resize(Resize {
            by: Point::new(x, y),
            origin,
            transform: self.transform,
            inverse: self.inverse,
        })
    }
}

/// `layout-child-modifiers`. The line then says where the next layer goes.
pub fn place(board: &Board, parent: &Bounds, inside: &Sides, line: &mut Line, at: usize) -> Result<Modifiers> {
    let child = line.children[at].clone();
    let (size, grown) = fill(board, parent, line, &child)?;
    let corner = corner(board, inside, line, &child, size);
    line.start = next(board, inside, line, &child, size);
    Modifiers::default().with(&grown).with_move(corner.minus(child.sides.origin))
}

/// `fill-modifiers`: the size that the layer will have and how it gets there.
fn fill(board: &Board, parent: &Bounds, line: &Line, child: &Child) -> Result<((f64, f64), Modifiers)> {
    let (item, sides) = (&child.item, &child.sides);
    let mut size = (sides.width, sides.height);
    let mut grown = Modifiers::default();
    if !(item.fills_width || item.fills_height) {
        return Ok((size, grown));
    }
    let turn = Turn::of(parent)?;
    let width = || {
        filled(
            board.is_row(),
            board.is_column(),
            line.width,
            line,
            child,
            &Axis::width(item, child.min_width),
        )
    };
    let height = || {
        filled(
            board.is_column(),
            board.is_row(),
            line.height,
            line,
            child,
            &Axis::height(item, child.min_height),
        )
    };
    if let Some(width) = item.fills_width.then(width).flatten() {
        size.0 = width;
        grown = grown.with(&turn.resize(sides.origin, width / sides.width, 1.0)?);
    }
    if let Some(height) = item.fills_height.then(height).flatten() {
        size.1 = height;
        grown = grown.with(&turn.resize(sides.origin, 1.0, height / sides.height)?);
    }
    Ok((size, grown))
}

/// The limits of a layer in one of its sides.
pub struct Axis {
    margin: f64,
    least: f64,
    most: f64,
}

impl Axis {
    pub fn width(item: &Item, least: f64) -> Self {
        Self {
            margin: item.margin_width(),
            least,
            most: item.max_width,
        }
    }

    pub fn height(item: &Item, least: f64) -> Self {
        Self {
            margin: item.margin_height(),
            least,
            most: item.max_height,
        }
    }
}

/// `calc-fill-width-data` and `calc-fill-height-data`: along the line what it was given, and across it the whole line.
fn filled(along: bool, across: bool, size: f64, line: &Line, child: &Child, axis: &Axis) -> Option<f64> {
    if along {
        return Some(greatest(child.along, 0.01));
    }
    across.then(|| within(least(size, line.to_bound), axis))
}

/// The size of a layer that fills this space.
pub fn within(space: f64, axis: &Axis) -> f64 {
    let target = greatest(space - axis.margin, 0.01);
    let most = greatest(axis.most, 0.01);
    // `clamp`.
    if target.is_nan() || target < axis.least {
        axis.least
    } else if target > most {
        most
    } else {
        target
    }
}

/// The first result of `get-child-position`: the corner of the layer.
fn corner(board: &Board, inside: &Sides, line: &Line, child: &Child, (width, height): (f64, f64)) -> Point {
    let [top, right, bottom, left] = child.item.margins;
    let own = [Place::Start, Place::Center, Place::End].contains(&child.item.align_self);
    let align = if own { child.item.align_self } else { board.align };
    let mut corner = line.start;
    if board.is_column() {
        corner = corner.plus(inside.down(top));
        corner = match align {
            Place::Start => corner.plus(inside.across(left)),
            Place::Center => corner
                .plus(inside.across(-(width / 2.0)))
                .plus(inside.across(line.width / 2.0 + (left - right) / 2.0)),
            Place::End => corner.plus(inside.across(-width)).plus(inside.across(line.width + -right)),
            _ => corner,
        };
    } else if board.is_row() {
        corner = match align {
            Place::Center => corner.plus(inside.down(-(height / 2.0))),
            Place::End => corner.plus(inside.down(-height)),
            _ => corner,
        };
        corner = corner.plus(inside.across(left));
        corner = match align {
            Place::Start => corner.plus(inside.down(top)),
            Place::Center => corner.plus(inside.down(line.height / 2.0 + (top - bottom) / 2.0)),
            Place::End => corner.plus(inside.down(line.height + -bottom)),
            _ => corner,
        };
    }
    corner.plus(inside.across(line.margin_x)).plus(inside.down(line.margin_y))
}

/// The second one: the corner of the layer after it.
fn next(board: &Board, inside: &Sides, line: &Line, child: &Child, (width, height): (f64, f64)) -> Point {
    let [top, right, bottom, left] = child.item.margins;
    let mut next = line.start;
    if board.is_row() {
        next = next.plus(inside.across(width + line.gap_column)).plus(inside.across(left + right));
    } else if board.is_column() {
        next = next.plus(inside.down(top + bottom)).plus(inside.down(height + line.gap_row));
    }
    next.plus(inside.across(line.margin_x)).plus(inside.down(line.margin_y))
}
