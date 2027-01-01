// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `app.common.geom.rect`.

use super::number::{almost_zero, max, min};
use crate::value::{Point, Rect};

impl Rect {
    /// `make-rect`: nothing is thinner than 0.01, and what has no numbers is the smallest one at 0.
    pub fn make(x: f64, y: f64, width: f64, height: f64) -> Self {
        if ![x, y, width, height].iter().all(|number| number.is_finite()) {
            return Self::make(0.0, 0.0, 0.01, 0.01);
        }
        let (width, height) = (max(width, 0.01), max(height, 0.01));
        Self {
            x,
            y,
            width,
            height,
            x1: x,
            y1: y,
            x2: x + width,
            y2: y + height,
        }
    }

    /// `corners->rect`.
    pub fn of_corners(a: Point, b: Point) -> Self {
        Self::make(min(a.x, b.x), min(a.y, b.y), (a.x - b.x).abs(), (a.y - b.y).abs())
    }

    /// `points->rect`.
    pub fn of_points(points: impl IntoIterator<Item = Point>) -> Option<Self> {
        let mut least = Point::new(f64::INFINITY, f64::INFINITY);
        let mut most = Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        for point in points {
            least = Point::new(min(least.x, point.x), min(least.y, point.y));
            most = Point::new(max(most.x, point.x), max(most.y, point.y));
        }
        (least.is_finite() && most.is_finite()).then(|| Self::make(least.x, least.y, most.x - least.x, most.y - least.y))
    }

    /// `center->rect`.
    pub fn around(center: Point, width: f64, height: f64) -> Option<Self> {
        let numbers = [center.x, center.y, width, height];
        numbers
            .iter()
            .all(|number| number.is_finite())
            .then(|| Self::make(center.x - width / 2.0, center.y - height / 2.0, width, height))
    }

    /// `rect->points`.
    pub fn corners(&self) -> [Point; 4] {
        let Self { x, y, .. } = *self;
        let (width, height) = (max(self.width, 0.01), max(self.height, 0.01));
        [
            Point::new(x, y),
            Point::new(x + width, y),
            Point::new(x + width, y + height),
            Point::new(x, y + height),
        ]
    }

    /// `contains-point?`.
    pub fn has(&self, point: Point) -> bool {
        let same = |a: f64, b: f64| almost_zero(a - b);
        let (x2, y2) = (self.x + self.width, self.y + self.height);
        (point.x > self.x || same(point.x, self.x))
            && (point.x < x2 || same(point.x, x2))
            && (point.y > self.y || same(point.y, self.y))
            && (point.y < y2 || same(point.y, y2))
    }

    /// `rect->point`.
    pub fn place(&self) -> Point {
        Point::new(self.x, self.y)
    }

    /// `rect->center`.
    pub fn center(&self) -> Point {
        Point::new(self.x + self.width / 2.0, self.y + self.height / 2.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_flat() {
        let rect = Rect::make(1.0, 2.0, 0.0, 5.0);
        assert_eq!((rect.width, rect.x2, rect.y2), (0.01, 1.01, 7.0));
        assert_eq!(Rect::make(f64::NAN, 2.0, 3.0, 5.0), Rect::make(0.0, 0.0, 0.01, 0.01));
    }

    #[test]
    fn around_points() {
        let points = [(3.0, 1.0), (-1.0, 4.0)].map(|(x, y)| Point::new(x, y));
        assert_eq!(Rect::of_points(points), Some(Rect::make(-1.0, 1.0, 4.0, 3.0)));
        assert_eq!(Rect::of_points([]), None);
    }
}
