// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Where two lines or curves of a path meet: the `*-intersect` functions of `app.common.types.path.helpers`.

use crate::geom::number::almost_zero;
use crate::path::{Command, Curve, Line, Segment, in_reach, place_in_line};
use crate::refused::{Refused, Result};
use crate::value::{Point, Rect};

/// How near two curves have to be to touch.
const TOUCH: f64 = 0.1;
/// Two meetings nearer than this are one.
const APART: f64 = 2.0;

/// `split-ts`, only for the first one: how far along it the other one cuts it.
pub fn cuts(one: &Segment, other: &Segment) -> Result<Vec<f64>> {
    Ok(match (one.command, other.command) {
        (Command::Line, Command::Line) => line_and_line(&one.as_line(), &other.as_line()).into_iter().collect(),
        (Command::Line, Command::Curve) => {
            let (line, curve) = (one.as_line(), other.as_curve());
            line_and_curve(&line, &curve).map(|t| place_in_line(&line, curve.at(t))).collect()
        }
        (Command::Curve, Command::Line) => line_and_curve(&other.as_line(), &one.as_curve()).collect(),
        (Command::Curve, Command::Curve) => curve_and_curve(&one.as_curve(), &other.as_curve())?,
        _ => Vec::new(),
    })
}

/// `line-line-intersect`.
fn line_and_line(one: &Line, other: &Line) -> Option<f64> {
    let (on_one, on_other) = one.crossing(other)?;
    (in_reach(on_one) && in_reach(on_other)).then_some(on_one)
}

/// `line-curve-intersect`: how far along the curve.
fn line_and_curve(line: &Line, curve: &Curve) -> impl Iterator<Item = f64> {
    let (line, curve) = (*line, *curve);
    curve.crossing(&line).filter(move |t| {
        let t = if almost_zero(*t) { 0.0 } else { *t };
        let on_line = place_in_line(&line, curve.at(t));
        (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&on_line)
    })
}

struct Meeting {
    one: Point,
    other: Point,
    distance: f64,
    on_one: f64,
}

/// `curve-curve-intersect`: how far along the first one.
fn curve_and_curve(one: &Curve, other: &Curve) -> Result<Vec<f64>> {
    let mut meetings = Vec::new();
    meet((one, 0.0, 1.0), (other, 0.0, 1.0), &mut meetings)?;
    meetings.sort_by(|a, b| a.distance.partial_cmp(&b.distance).unwrap_or(std::cmp::Ordering::Equal));
    let mut kept: Vec<Meeting> = Vec::new();
    for meeting in meetings {
        let far = |kept: &Meeting| meeting.one.distance(kept.one) >= APART && meeting.other.distance(kept.other) >= APART;
        if kept.iter().all(far) {
            kept.push(meeting);
        }
    }
    Ok(kept.iter().map(|meeting| meeting.on_one).collect())
}

/// `check-range`: both curves are cut in halves while their rectangles touch.
fn meet((one, from1, to1): (&Curve, f64, f64), (other, from2, to2): (&Curve, f64, f64), found: &mut Vec<Meeting>) -> Result<()> {
    if !touch(around(one, from1, to1)?, around(other, from2, to2)?) {
        return Ok(());
    }
    let (p1, p2) = (one.at(from1), other.at(from2));
    let distance = p1.distance(p2);
    if distance < TOUCH {
        found.push(Meeting {
            one: p1,
            other: p2,
            distance,
            on_one: to_four_decimals(from1),
        });
        return Ok(());
    }
    let (half1, half2) = (from1 + (to1 - from1) / 2.0, from2 + (to2 - from2) / 2.0);
    for (from1, to1) in [(from1, half1), (half1, to1)] {
        for (from2, to2) in [(from2, half2), (half2, to2)] {
            meet((one, from1, to1), (other, from2, to2), found)?;
        }
    }
    Ok(())
}

/// `curve-range->rect`.
fn around(curve: &Curve, from: f64, to: f64) -> Result<Rect> {
    curve
        .part(from, to)
        .extent()
        .ok_or_else(|| Refused::new("a curve has a size that is not a number"))
}

/// `overlaps-rects?`.
pub fn touch(a: Rect, b: Rect) -> bool {
    let (right_a, bottom_a) = (a.x + a.width, a.y + a.height);
    let (right_b, bottom_b) = (b.x + b.width, b.y + b.height);
    let same = |one: f64, other: f64| almost_zero(one - other);
    (right_a > b.x || same(right_a, b.x))
        && (right_b >= a.x || same(right_b, a.x))
        && (b.y <= bottom_a || same(b.y, bottom_a))
        && (a.y <= bottom_b || same(a.y, bottom_b))
}

/// `precision` with 4, with the rounding of JavaScript.
fn to_four_decimals(value: f64) -> f64 {
    let scaled = value * 10_000.0;
    let below = scaled.floor();
    (if scaled - below >= 0.5 { below + 1.0 } else { below }) / 10_000.0
}
