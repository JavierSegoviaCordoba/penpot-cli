// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! How big is what a board has inside: `app.common.geom.shapes.flex-layout.bounds`, for the boards that take that size.

use super::bounds_map::BoundsMap;
use super::layout::{Board, Item, Place};
use super::least_size::least_size;
use super::points::{Sides, greatest, pad};
use crate::geom::{Bounds, in_parent};
use crate::refused::Result;
use crate::value::{Point, Shape};

/// `layout-content-bounds`.
pub fn content_bounds(map: &BoundsMap, board: &Shape, children: &[&Shape]) -> Result<Bounds> {
    let parent = map.get(board.id())?;
    let board = Board::of(board)?;
    let points = content_points(map, &board, &parent, children)?;
    if points.is_empty() {
        return Ok(parent);
    }
    let shared = [Place::Evenly, Place::Around].contains(&board.justify);
    let lines = board.content == Place::Evenly;
    let row = if (board.is_column() && shared) || (board.is_row() && lines) {
        board.gap_row
    } else {
        0.0
    };
    let column = if (board.is_row() && shared) || (board.is_column() && lines) {
        board.gap_column
    } else {
        0.0
    };
    let [top, right, bottom, left] = board.written_paddings;
    let paddings = [-(top + row), -(right + column), -(bottom + row), -(left + column)];
    Ok(pad(&in_parent(&points, &parent), paddings))
}

/// `layout-content-points`: the corners of each layer with its margins.
fn content_points(map: &BoundsMap, board: &Board, parent: &Bounds, children: &[&Shape]) -> Result<Vec<Point>> {
    let mut order: Vec<&Shape> = children.to_vec();
    if !board.reverse {
        order.reverse();
    }
    let sides = Sides::of(parent);
    let mut shift = Point::new(0.0, 0.0);
    let mut found = Vec::new();
    for child in order {
        let (item, bounds) = (Item::of(child)?, map.get(child.id())?);
        let points = if item.fills_width || item.fills_height {
            let own = Sides::of(&bounds);
            let least = least_size(map, child, &item, &own)?;
            filling_points(board, &sides, &item, &own, least, &mut shift)
        } else {
            bounds.iter().map(|point| point.plus(shift)).collect()
        };
        found.extend(pad(&in_parent(&points, parent), item.margins.map(|margin| -margin)));
    }
    Ok(found)
}

/// `child-layout-bound-points`: a layer that fills counts as its least size. The ones after it move what it gives back, which is `shift`.
fn filling_points(board: &Board, parent: &Sides, item: &Item, own: &Sides, (width, height): (f64, f64), shift: &mut Point) -> Vec<Point> {
    let (row, column) = (board.is_row(), board.is_column());
    let base = match board.align {
        Place::Center if row => own.origin.plus(parent.down(own.height / 2.0)),
        Place::End if row => own.origin.plus(parent.down(own.height)),
        Place::Center if column => own.origin.plus(parent.across(own.width / 2.0)),
        Place::End if column => own.origin.plus(parent.across(own.width)),
        _ => own.origin,
    };
    let (width, height) = (greatest(width, 0.01), greatest(height, 0.01));
    let base = base.plus(*shift);
    let mut points = vec![base, base.plus(parent.across(0.01)), base.plus(parent.down(0.01))];
    let across = |length: f64| if row { parent.down(length) } else { parent.across(length) };
    let thickness = if row { height } else { width };
    if row {
        points.push(base.plus(parent.across(width)));
    } else if column {
        points.push(base.plus(parent.down(height)));
    }
    match board.align {
        _ if !row && !column => {}
        Place::Start => points.push(base.plus(across(thickness))),
        Place::Center => points.extend([base.plus(across(thickness / 2.0)), base.minus(across(thickness / 2.0))]),
        Place::End => points.push(base.minus(across(thickness))),
        _ => {}
    }
    if row && item.fills_width {
        *shift = shift.minus(parent.across(own.width + width));
    }
    if column && item.fills_height {
        *shift = shift.minus(parent.down(own.height + height));
    }
    points
}
