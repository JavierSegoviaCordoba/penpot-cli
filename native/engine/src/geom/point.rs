// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `app.common.geom.point`.

use super::number::{almost_zero, hypot};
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

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}
