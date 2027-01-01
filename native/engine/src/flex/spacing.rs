// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The gaps and the margins that share the free space of a line: `add-line-spacing` of `app.common.geom.shapes.flex-layout.layout-data`.

use super::layout::{Board, Place};
use super::lines::Line;
use super::points::{Sides, greatest};

pub fn space(board: &Board, inside: &Sides, auto: bool, line: &mut Line) {
    let (auto_width, auto_height) = (board.auto_width || auto, board.auto_height || auto);
    (line.gap_row, line.gap_column) = (board.gap_row, board.gap_column);
    let count = line.count();
    if board.is_row() {
        let free = inside.width - line.width;
        line.margin_x = margin(board.justify, board.gap_column, free, count, auto_width);
        line.gap_column = match board.justify {
            Place::Around if auto_width => 0.0,
            justify => gap(justify, board.gap_column, free, count, auto_width),
        };
    } else if board.is_column() {
        let free = inside.height - line.height;
        line.margin_y = margin(board.justify, board.gap_row, free, count, auto_height);
        line.gap_row = gap(board.justify, board.gap_row, free, count, auto_height);
    }
}

/// Before the first layer and, as its next one begins after it, before each one.
fn margin(justify: Place, gap: f64, free: f64, count: f64, auto: bool) -> f64 {
    match justify {
        Place::Evenly | Place::Around if auto => gap,
        Place::Evenly => greatest(gap, free / (count + 1.0)),
        Place::Around => greatest(gap, free / count) / 2.0,
        _ => 0.0,
    }
}

fn gap(justify: Place, gap: f64, free: f64, count: f64, auto: bool) -> f64 {
    match justify {
        Place::Evenly => 0.0,
        Place::Around => greatest(gap, free / count) / 2.0,
        Place::Between if !auto && count > 1.0 => greatest(gap, free / (count - 1.0)),
        _ => gap,
    }
}
