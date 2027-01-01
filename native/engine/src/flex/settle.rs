// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The size of each line and where it begins: `add-lines-positions` of `app.common.geom.shapes.flex-layout.layout-data`.

use super::layout::{Board, Place};
use super::line_start::{first_line, next_line, start_of};
use super::lines::Line;
use super::points::{Sides, greatest, least};
use super::share::{Share, distribute};
use crate::refused::Result;

/// What is left for the layers of a line without their gaps.
fn without_gaps(board: &Board, line: &Line, size: f64, gap: f64) -> f64 {
    let gaps = match board.justify {
        Place::Evenly => line.count() + 1.0,
        Place::Around => line.count(),
        _ => line.count() - 1.0,
    };
    size - gap * gaps
}

pub fn settle(board: &Board, inside: &Sides, auto: bool, lines: &mut [Line]) -> Result<()> {
    if lines.is_empty() {
        return Ok(());
    }
    let (auto_width, auto_height) = (board.auto_width || auto, board.auto_height || auto);
    if board.is_row() {
        for line in lines.iter_mut() {
            let available = without_gaps(board, line, inside.width, board.gap_column);
            let wanted = greatest(line.min_width, least(available, line.max_width));
            line.width = if auto_width { line.min_width } else { wanted };
        }
        let limits = lines.iter().map(|line| (line.min_height, line.max_height)).collect();
        let heights = thickness(board, inside.height, board.gap_row, auto_height, limits)?;
        lines.iter_mut().zip(heights).for_each(|(line, height)| line.height = height);
    } else if board.is_column() {
        for line in lines.iter_mut() {
            let available = without_gaps(board, line, inside.height, board.gap_row);
            let wanted = greatest(line.min_height, least(available, line.max_height));
            line.height = if auto_height { line.min_height } else { wanted };
        }
        let limits = lines.iter().map(|line| (line.min_width, line.max_width)).collect();
        let widths = thickness(board, inside.width, board.gap_column, auto_width, limits)?;
        lines.iter_mut().zip(widths).for_each(|(line, width)| line.width = width);
    }
    to_bounds(board, inside, lines);

    let totals = lines
        .iter()
        .fold((0.0, 0.0), |(width, height), line| (width + line.width, height + line.height));
    let count = lines.len() as f64;
    let mut base = first_line(board, inside, totals, count);
    for line in lines {
        let next = next_line(board, inside, line, base, totals, count);
        line.start = start_of(board, inside, line, base);
        base = next;
    }
    Ok(())
}

/// The size of each line across it: their least, their most, or something between both when they do not fit.
fn thickness(board: &Board, size: f64, gap: f64, auto: bool, limits: Vec<(f64, f64)>) -> Result<Vec<f64>> {
    let count = limits.len() as f64;
    let (least, most) = limits.iter().fold((0.0, 0.0), |(least, most), line| (least + line.0, most + line.1));
    let stretch = if board.content == Place::Stretch && !auto {
        (size - gap * (count - 1.0) - most) / count
    } else {
        0.0
    };
    let available = size - (count - 1.0) * gap;

    let mut shares: Vec<Share> = limits.into_iter().map(|(least, most)| Share { now: None, least, most }).collect();
    if least >= available || auto {
        shares.iter_mut().for_each(|share| share.now = Some(share.least));
    }
    if most <= available && !auto {
        shares.iter_mut().for_each(|share| share.now = Some(share.most + stretch));
    }
    if least < available && available < most && !auto {
        distribute(least, available, &mut shares)?;
    }
    Ok(shares.into_iter().map(|share| share.now.unwrap_or(0.0)).collect())
}

/// What limits a layer that fills a line.
fn to_bounds(board: &Board, inside: &Sides, lines: &mut [Line]) {
    let mut rest = if board.is_row() { inside.height } else { inside.width };
    for line in lines {
        line.to_bound = rest;
        rest = if board.is_row() {
            rest - line.height - board.gap_row
        } else {
            rest - line.width - board.gap_column
        };
    }
}
