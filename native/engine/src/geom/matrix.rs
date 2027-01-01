// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `app.common.geom.matrix`.

use super::number::{almost_zero, close};
use crate::value::{Matrix, Point};

/// The numbers that the server takes, `app.common.schema/safe-double`.
const MOST: f64 = 2_147_483_647.0;
const LEAST: f64 = -2_147_483_648.0;

impl Matrix {
    /// `matrix` with nothing, and `base`.
    pub const UNIT: Self = Self::new(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);

    pub const fn new(a: f64, b: f64, c: f64, d: f64, e: f64, f: f64) -> Self {
        Self { a, b, c, d, e, f }
    }

    /// `translate-matrix`.
    pub fn translation(by: Point) -> Self {
        Self::new(1.0, 0.0, 0.0, 1.0, by.x, by.y)
    }

    /// `scale-matrix`.
    pub fn scaling(by: Point) -> Self {
        Self::new(by.x, 0.0, 0.0, by.y, 0.0, 0.0)
    }

    /// `multiply`.
    pub fn times(&self, m: &Self) -> Self {
        Self::new(
            self.a * m.a + self.c * m.b,
            self.b * m.a + self.d * m.b,
            self.a * m.c + self.c * m.d,
            self.b * m.c + self.d * m.d,
            self.a * m.e + self.c * m.f + self.e,
            self.b * m.e + self.d * m.f + self.f,
        )
    }

    /// `transform-in`.
    pub fn around(&self, center: Point) -> Self {
        Self::UNIT
            .times(&Self::translation(center))
            .times(self)
            .times(&Self::translation(center.negate()))
    }

    /// `inverse`. There is none when it leaves no area.
    pub fn inverse(&self) -> Option<Self> {
        let Self { a, b, c, d, e, f } = *self;
        let det = a * d - c * b;
        if almost_zero(det) {
            return None;
        }
        let [e, f] = [(c * f - d * e) / det, (b * e - a * f) / det];
        Some(Self::new(d / det, -b / det, -c / det, a / det, e, f))
    }

    /// `close?`.
    pub fn close(&self, other: &Self) -> bool {
        self.numbers().into_iter().zip(other.numbers()).all(|(a, b)| close(a, b))
    }

    /// `unit?`.
    pub fn is_unit(&self) -> bool {
        self.close(&Self::UNIT)
    }

    /// `move?`.
    pub fn is_move(&self) -> bool {
        almost_zero(self.a - 1.0) && almost_zero(self.b) && almost_zero(self.c) && almost_zero(self.d - 1.0)
    }

    /// `valid-matrix?`.
    pub fn is_valid(&self) -> bool {
        self.numbers().iter().all(|number| (LEAST..=MOST).contains(number))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_matrix_and_its_inverse() {
        let quarter = Matrix::new(0.0, 1.0, -1.0, 0.0, 0.0, 0.0).around(Point::new(10.0, 20.0));
        assert_eq!(Point::new(12.0, 20.0).transform(&quarter), Point::new(10.0, 22.0));
        assert!(quarter.times(&quarter.inverse().unwrap()).is_unit());
        assert!(Matrix::scaling(Point::new(1.0, 0.0)).inverse().is_none());
    }

    #[test]
    fn what_is_only_a_move() {
        assert!(Matrix::translation(Point::new(5.0, 5.0)).is_move());
        assert!(!Matrix::translation(Point::new(5.0, 5.0)).is_unit());
        assert!(!Matrix::scaling(Point::new(1.01, 1.0)).is_move());
        assert!(!Matrix::new(f64::NAN, 0.0, 0.0, 1.0, 0.0, 0.0).is_valid());
    }
}
