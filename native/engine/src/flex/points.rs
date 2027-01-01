// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `app.common.geom.shapes.points`, the part that only the layouts use.

use crate::geom::Bounds;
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
