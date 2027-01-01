// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `app.common.geom.point`.

use super::number::{almost_zero, close, hypot};
use super::trigonometry::degrees;
use crate::value::{Matrix, Point};

impl Point {
    pub fn plus(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y)
    }

    /// `subtract`.
    pub fn minus(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y)
    }

    pub fn negate(self) -> Self {
        Self::new(-self.x, -self.y)
    }

    pub fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y
    }

    pub fn distance(self, other: Self) -> f64 {
        hypot(self.x - other.x, self.y - other.y)
    }

    pub fn transform(self, m: &Matrix) -> Self {
        let Self { x, y } = self;
        Self::new(x * m.a + y * m.c + m.e, x * m.b + y * m.d + m.f)
    }

    /// `almost-zero?`.
    pub fn almost_zero(self) -> bool {
        almost_zero(self.x) && almost_zero(self.y)
    }

    /// `close?`.
    pub fn close(self, other: Self) -> bool {
        close(self.x, other.x) && close(self.y, other.y)
    }

    pub fn length(self) -> f64 {
        hypot(self.x, self.y)
    }

    pub fn scale(self, by: f64) -> Self {
        Self::new(self.x * by, self.y * by)
    }

    /// `unit`.
    pub fn unit(self) -> Self {
        let length = self.length();
        if almost_zero(length) {
            return Self::new(0.0, 0.0);
        }
        Self::new(self.x / length, self.y / length)
    }

    /// `angle-with-other`, in degrees.
    pub fn angle_with(self, other: Self) -> f64 {
        let (one, two) = (self.length(), other.length());
        if almost_zero(one) || almost_zero(two) {
            return 0.0;
        }
        let cosine = (self.x * other.x + self.y * other.y) / (one * two);
        let angle = degrees(libm::acos(cosine.clamp(-1.0, 1.0)));
        if angle.is_nan() { 0.0 } else { angle }
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

/// `line-line-intersect` of `app.common.geom.shapes.intersect`: where the line a-b meets c-d.
pub fn intersect(a: Point, b: Point, c: Point, d: Point) -> Point {
    let (a1, b1) = (b.y - a.y, a.x - b.x);
    let c1 = a1 * a.x + b1 * a.y;
    let (a2, b2) = (d.y - c.y, c.x - d.x);
    let c2 = a2 * c.x + b2 * c.y;
    let det = a1 * b2 - a2 * b1;
    let det = if almost_zero(det) { 0.001 } else { det };
    Point::new((b2 * c1 - b1 * c2) / det, (c2 * a1 - c1 * a2) / det)
}
