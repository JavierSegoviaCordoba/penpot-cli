// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Where each line begins: `app.common.geom.shapes.flex-layout.positions`, all but the place of each layer.
//! The totals are the widths and the heights of all the lines together.

use super::layout::{Board, Place};
use super::lines::Line;
use super::points::{Sides, greatest};
use crate::value::Point;

/// `get-base-line`: the corner of the first line.
pub fn first_line(board: &Board, inside: &Sides, (total_width, total_height): (f64, f64), count: f64) -> Point {
    let place = if board.wrap { board.content } else { board.align };
    let shift = |size: f64, total: f64, gap: f64| {
        let gaps = (count - 1.0) * gap;
        match place {
            Place::Center => Some((size - total - gaps) / 2.0),
            Place::End => Some(size - total - gaps),
            Place::Around if board.wrap => Some(greatest(gaps, (size - total) / count / 2.0)),
            Place::Evenly if board.wrap => Some(greatest(gaps, (size - total) / (count + 1.0))),
            _ => None,
        }
    };
    let moved = if board.is_row() {
        shift(inside.height, total_height, board.gap_row).map(|by| inside.down(by))
    } else if board.is_column() {
        shift(inside.width, total_width, board.gap_column).map(|by| inside.across(by))
    } else {
        None
    };
    moved.map_or(inside.origin, |by| inside.origin.plus(by))
}

/// `get-next-line`: the corner of the line after this one.
pub fn next_line(board: &Board, inside: &Sides, line: &Line, base: Point, (total_width, total_height): (f64, f64), count: f64) -> Point {
    let gap = |auto: bool, size: f64, total: f64, gap: f64| {
        let free = size - total;
        match board.content {
            _ if auto => gap,
            Place::Stretch | Place::Around => free / count,
            Place::Between => free / (count - 1.0),
            Place::Evenly => free / (count + 1.0),
            _ => gap,
        }
    };
    if board.is_row() {
        let between = gap(board.auto_height, inside.height, total_height, board.gap_row);
        base.plus(inside.down(line.height + greatest(board.gap_row, between)))
    } else if board.is_column() {
        let between = gap(board.auto_width, inside.width, total_width, board.gap_column);
        base.plus(inside.across(line.width + greatest(board.gap_column, between)))
    } else {
        base
    }
}

/// `get-start-line`: where the first layer of a line goes. When the gaps share the free space, that is its corner.
pub fn start_of(board: &Board, inside: &Sides, line: &Line, base: Point, (total_width, total_height): (f64, f64), count: f64) -> Point {
    let _ = (total_width, total_height, count);
    if board.justify.is_shared() {
        return base;
    }
    let (sizes, size, gap): (fn(&Sides, f64) -> Point, f64, f64) = if board.is_row() {
        (Sides::across, inside.width, board.gap_column)
    } else if board.is_column() {
        (Sides::down, inside.height, board.gap_row)
    } else {
        return base;
    };
    let taken = if board.is_row() { line.width } else { line.height } + gap * (line.count() - 1.0);
    match board.justify {
        Place::Center => base.plus(sizes(inside, size / 2.0)).minus(sizes(inside, taken / 2.0)),
        Place::End => base.plus(sizes(inside, size)).minus(sizes(inside, taken)),
        _ => base,
    }
}
