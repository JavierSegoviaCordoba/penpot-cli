// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `content-intersect-split`: the lines of a path, cut where the other path goes through them.

use super::crossing::{cuts, touch};
use crate::path::{Command, Curve, Segment, between, with_previous};
use crate::refused::{Refused, Result};
use crate::value::Rect;

/// A line with the rectangle around it. A move has none.
type Placed = (Segment, Option<Rect>);

/// `split-content`, for a path that the other one, with its rectangle, goes through.
pub fn cut(content: &[Segment], other: &[Segment], around_other: Rect) -> Result<Vec<Segment>> {
    let others: Vec<Placed> = other.iter().copied().map(placed).collect::<Result<_>>()?;
    let mut all = Vec::new();
    for segment in content {
        all.extend(cut_one(placed(*segment)?, &others, around_other)?);
    }
    Ok(all)
}

/// `split-segment-on-content`.
fn cut_one(segment: Placed, others: &[Placed], around_other: Rect) -> Result<Vec<Segment>> {
    let Some(around) = segment.1.filter(|around| touch(*around, around_other)) else {
        return Ok(vec![segment.0]);
    };
    let mut parts = vec![segment];
    for other in others.iter().filter(|(_, rect)| rect.is_some_and(|rect| touch(around, rect))) {
        let mut next = Vec::new();
        for part in parts {
            next.extend(cut_by(part, other)?);
        }
        parts = next;
    }
    Ok(parts.into_iter().map(|(segment, _)| segment).collect())
}

fn cut_by(part: Placed, other: &Placed) -> Result<Vec<Placed>> {
    let (Some(one), Some(two)) = (part.1, other.1) else {
        return Ok(vec![part]);
    };
    if !touch(one, two) {
        return Ok(vec![part]);
    }
    let pieces = pieces(&part.0, cuts(&part.0, &other.0)?);
    with_previous(pieces, Some(part.0.from)).into_iter().map(placed).collect()
}

/// `split-command`, with `split-line-to-ranges` and `split-curve-to-ranges`.
fn pieces(segment: &Segment, mut cuts: Vec<f64>) -> Vec<Segment> {
    cuts.retain(|t| *t > 0.0 && *t < 1.0);
    if cuts.is_empty() {
        return vec![*segment];
    }
    cuts.push(1.0);
    cuts.sort_by(f64::total_cmp);
    cuts.dedup();
    if segment.command == Command::Line {
        return cuts.into_iter().map(|t| Segment::line(between(segment.from, segment.to, t))).collect();
    }
    let curve = segment.as_curve();
    let from = std::iter::once(0.0).chain(cuts.iter().copied());
    let piece = |(from, to)| {
        let Curve { to, one, two, .. } = curve.part(from, to);
        Segment::curve(to, one, two)
    };
    from.zip(cuts.iter().copied()).map(piece).collect()
}

/// `command->selrect`.
fn placed(segment: Segment) -> Result<Placed> {
    let around = match segment.command {
        Command::Line => Rect::of_points([segment.from, segment.to]),
        Command::Curve => segment.as_curve().extent(),
        _ => return Ok((segment, None)),
    };
    let around = around.ok_or_else(|| Refused::new("a line has a size that is not a number"))?;
    Ok((segment, Some(around)))
}
