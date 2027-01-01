// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `app.common.geom.shapes.points`, the part that only the layouts use.

use crate::geom::{Bounds, intersect, number};
use crate::value::Point;

/// `max` of ClojureScript, that is not the one of `Math`: a NaN wins, and between two zeros the second one does.
pub fn greatest(a: f64, b: f64) -> f64 {
    if a.is_nan() || a > b { a } else { b }
}

/// `min` of ClojureScript.
pub fn least(a: f64, b: f64) -> f64 {
    if a.is_nan() || a < b { a } else { b }
}

/// The sides of a board, that can be turned.
#[derive(Clone, Copy, Debug)]
pub struct Sides {
    pub origin: Point,
    pub width: f64,
    pub height: f64,
    across: Point,
    down: Point,
}

impl Sides {
    pub fn of(bounds: &Bounds) -> Self {
        let (across, down) = (bounds[1].minus(bounds[0]), bounds[3].minus(bounds[0]));
        Self {
            origin: bounds[0],
            width: greatest(0.01, across.length()),
            height: greatest(0.01, down.length()),
            across: across.unit(),
            down: down.unit(),
        }
    }

    /// `start-hv`.
    pub fn across(&self, length: f64) -> Point {
        self.across.scale(length)
    }

    /// `start-vv`.
    pub fn down(&self, length: f64) -> Point {
        self.down.scale(length)
    }
}

/// `pad-points`: the corners that much more inside. The sides go as in the styles: top, right, bottom and left.
pub fn pad(bounds: &Bounds, [top, right, bottom, left]: [f64; 4]) -> Bounds {
    let [a, b, c, d] = *bounds;
    let sides = Sides::of(bounds);
    let (top, left) = (sides.down(top), sides.across(left));
    let (right, bottom) = (a.minus(b).unit().scale(right), a.minus(d).unit().scale(bottom));
    [
        a.plus(left).plus(top),
        b.plus(right).plus(top),
        c.plus(right).plus(bottom),
        d.plus(left).plus(bottom),
    ]
}

/// `axis-aligned?`.
fn aligned(points: &[Point]) -> bool {
    let [a, b, _, d] = points else { return false };
    let (across, down) = (b.minus(*a), d.minus(*a));
    number::almost_zero(across.y) && number::almost_zero(down.x) && across.x > 0.0 && down.y > 0.0
}

/// `parent-coords-bounds` and `merge-parent-coords-bounds`: the smallest box around any points with the sides of a board.
pub fn around(points: &[Point], parent: &Bounds) -> Bounds {
    if points.is_empty() {
        return *parent;
    }
    if let Ok(corners) = Bounds::try_from(points)
        && aligned(points)
        && aligned(parent)
    {
        return corners;
    }
    let [start, right, _, bottom] = *parent;
    let (across, down) = (right.minus(start), bottom.minus(start));
    let (mut low, mut high) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for point in points.iter().filter(|point| point.is_finite()) {
        let places = [along(*point, start, right, down), along(*point, start, bottom, across)];
        for axis in 0..2 {
            low[axis] = number::min(low[axis], places[axis]);
            high[axis] = number::max(high[axis], places[axis]);
        }
    }
    let column = |at: f64| (start.plus(across.scale(at)), start.plus(across.scale(at)).plus(down));
    let row = |at: f64| (start.plus(down.scale(at)), start.plus(down.scale(at)).plus(across));
    let corner = |x: f64, y: f64| {
        let ((a, b), (c, d)) = (row(y), column(x));
        intersect(a, b, c, d)
    };
    [
        corner(low[0], low[1]),
        corner(high[0], low[1]),
        corner(high[0], high[1]),
        corner(low[0], high[1]),
    ]
}

/// `project-t`: how far along a side a point is, going to it in the direction of the other one.
fn along(point: Point, start: Point, end: Point, other: Point) -> f64 {
    let side = end.minus(start);
    let met = intersect(point, point.plus(other), start, end);
    if !number::almost_zero(side.x) {
        (met.x - start.x) / side.x
    } else if !number::almost_zero(side.y) {
        (met.y - start.y) / side.y
    } else {
        0.0
    }
}
