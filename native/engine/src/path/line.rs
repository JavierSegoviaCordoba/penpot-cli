// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The straight lines of `app.common.types.path.helpers`.

use crate::geom::number::almost_zero;
use crate::value::Point;

#[derive(Clone, Copy, Debug)]
pub struct Line {
    pub from: Point,
    pub to: Point,
}

/// `s=`.
pub fn same(a: f64, b: f64) -> bool {
    almost_zero(a - b)
}

/// Inside from 0 to 1, with both ends and what is almost at them.
pub fn in_reach(t: f64) -> bool {
    (t > 0.0 || same(t, 0.0)) && (t < 1.0 || same(t, 1.0))
}

/// `get-line-tval`: how far along the line a point is.
pub fn place_in_line(line: &Line, point: Point) -> f64 {
    let Line { from, to } = line;
    match (same(from.x, to.x), same(from.y, to.y)) {
        (true, true) => f64::INFINITY,
        (true, false) => (point.y - from.y) / (to.y - from.y),
        _ => (point.x - from.x) / (to.x - from.x),
    }
}

impl Line {
    /// `line-values`.
    pub fn at(&self, t: f64) -> Point {
        self.from.plus(self.to.minus(self.from).scale(t))
    }

    /// `line-windup`.
    pub fn winding(&self, t: f64) -> i32 {
        let y = self.at(t).y;
        let (before, after) = (y - self.from.y, y - self.to.y);
        if after > 0.0 && !same(y, self.to.y) {
            1
        } else if after < 0.0 && !same(y, self.to.y) {
            -1
        } else if before < 0.0 {
            1
        } else if before > 0.0 {
            -1
        } else {
            0
        }
    }

    /// `line-has-point?`.
    fn passes(&self, point: Point) -> bool {
        let Self { from, to } = self;
        if same(from.x, to.x) {
            return same(point.x, from.x);
        }
        let slope = (to.y - from.y) / (to.x - from.x);
        same(point.y, slope * point.x + -slope * from.x + from.y)
    }

    /// `segment-has-point?`.
    pub fn has(&self, point: Point) -> bool {
        self.passes(point) && in_reach(place_in_line(self, point))
    }

    /// `line-line-crossing`: how far along each line they meet.
    pub fn crossing(&self, other: &Self) -> Option<(f64, f64)> {
        let (Self { from: p1, to: p2 }, Self { from: p3, to: p4 }) = (*self, *other);
        let one = p1.x * p2.y - p1.y * p2.x;
        let two = p3.x * p4.y - p3.y * p4.x;
        let x = (p3.x - p4.x) * one - (p1.x - p2.x) * two;
        let y = (p3.y - p4.y) * one - (p1.y - p2.y) * two;
        let d = (p1.x - p2.x) * (p3.y - p4.y) - (p1.y - p2.y) * (p3.x - p4.x);
        if !almost_zero(d) {
            let at = Point::new(x / d, y / d);
            return Some((place_in_line(self, at), place_in_line(other, at)));
        }
        if self.passes(p3) {
            Some((place_in_line(self, p3), 0.0))
        } else if self.passes(p4) {
            Some((place_in_line(self, p4), 1.0))
        } else if other.passes(p2) {
            Some((1.0, place_in_line(other, p2)))
        } else if other.passes(p1) {
            Some((0.0, place_in_line(other, p1)))
        } else {
            None
        }
    }
}
