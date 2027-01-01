// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The curves of `app.common.types.path.helpers`.

use super::line::{Line, same};
use super::roots::roots;
use crate::geom::{direction, radians, sine_cosine};
use crate::value::{Matrix, Point, Rect};

/// From one point to another one, with its two handles.
#[derive(Clone, Copy, Debug)]
pub struct Curve {
    pub from: Point,
    pub to: Point,
    pub one: Point,
    pub two: Point,
}

/// `lerp`.
pub fn between(a: Point, b: Point, t: f64) -> Point {
    let number = |a: f64, b: f64| (1.0 - t) * a + t * b;
    Point::new(number(a.x, b.x), number(a.y, b.y))
}

impl Curve {
    fn numbers(&self, pick: fn(&Point) -> f64) -> [f64; 4] {
        [&self.from, &self.one, &self.two, &self.to].map(pick)
    }

    /// `curve-values`.
    pub fn at(&self, t: f64) -> Point {
        let t2 = t * t;
        let t3 = t2 * t;
        let start = -t3 + 3.0 * t2 + -3.0 * t + 1.0;
        let one = 3.0 * t3 + -6.0 * t2 + 3.0 * t;
        let two = -3.0 * t3 + 3.0 * t2;
        let number = |[a, b, c, d]: [f64; 4]| a * start + b * one + c * two + d * t3;
        Point::new(number(self.numbers(|p| p.x)), number(self.numbers(|p| p.y)))
    }

    /// `curve-extremities`, as points: where the curve turns back.
    pub fn turns(&self) -> impl Iterator<Item = Point> {
        let turns = [self.numbers(|p| p.x), self.numbers(|p| p.y)].into_iter().flat_map(|[c0, c1, c2, c3]| {
            let a = -3.0 * c0 + 9.0 * c1 + -9.0 * c2 + 3.0 * c3;
            let b = 6.0 * c0 + -12.0 * c1 + 6.0 * c2;
            let c = 3.0 * c1 + -3.0 * c0;
            roots(a, b, c, 0.0)
        });
        turns.filter(|t| *t > 0.01 && *t < 0.99).map(|t| self.at(t))
    }

    /// `curve-tangent`.
    pub fn tangent(&self, t: f64) -> Point {
        let t2 = t * t;
        let number = |[c0, c1, c2, c3]: [f64; 4]| {
            c0 * (-3.0 * t2 + 6.0 * t + -3.0) + c1 * (9.0 * t2 + -12.0 * t + 3.0) + c2 * (-9.0 * t2 + 6.0 * t) + c3 * (3.0 * t2)
        };
        Point::new(number(self.numbers(|p| p.x)), number(self.numbers(|p| p.y))).unit()
    }

    /// `curve-split`.
    fn split(&self, t: f64) -> (Self, Self) {
        let p1 = between(self.from, self.one, t);
        let p2 = between(self.one, self.two, t);
        let p3 = between(self.two, self.to, t);
        let p4 = between(p1, p2, t);
        let p5 = between(p2, p3, t);
        let middle = between(p4, p5, t);
        let first = Self {
            to: middle,
            one: p1,
            two: p4,
            ..*self
        };
        let second = Self {
            from: middle,
            one: p5,
            two: p3,
            ..*self
        };
        (first, second)
    }

    /// `subcurve-range`.
    pub fn part(&self, t1: f64, t2: f64) -> Self {
        let (t1, t2) = if t1 < t2 { (t1, t2) } else { (t2, t1) };
        self.split(t1).1.split((t2 - t1) / (1.0 - t1)).0
    }

    /// The rectangle around the curve.
    pub fn extent(&self) -> Option<Rect> {
        Rect::of_points([self.from, self.to].into_iter().chain(self.turns()))
    }

    /// `line-curve-crossing`: how far along the curve the line, without its ends, goes through it.
    pub fn crossing(&self, line: &Line) -> impl Iterator<Item = f64> + use<> {
        let theta = direction(line.to.y - line.from.y, line.to.x - line.from.x);
        let (sine, cosine) = sine_cosine(radians(-theta));
        let turned = Matrix::UNIT
            .times(&Matrix::new(cosine, sine, -sine, cosine, 0.0, 0.0))
            .times(&Matrix::translation(line.from.negate()));
        let [pa, pd, pb, pc] = [self.from, self.to, self.one, self.two].map(|point| point.transform(&turned).y);
        let a = 3.0 * pa + -6.0 * pb + 3.0 * pc;
        let b = -3.0 * pa + 3.0 * pb;
        let d = -pa + 3.0 * pb + -3.0 * pc + pd;
        roots(a, b, pa, d).filter(|t| *t >= 0.0 && *t <= 1.0)
    }

    /// `curve-has-point?`.
    pub fn has(&self, point: Point) -> bool {
        self.has_between(point, 0.0, 1.0)
    }

    fn has_between(&self, point: Point, from: f64, to: f64) -> bool {
        if !self.part(from, to).extent().is_some_and(|extent| extent.has(point)) {
            return false;
        }
        if same(from, to) {
            return self.at(from).distance(point) < 0.1;
        }
        let half = from + (to - from) / 2.0;
        self.has_between(point, from, half) || self.has_between(point, half, to)
    }

    /// `curve-windup`.
    pub fn winding(&self, t: f64) -> i32 {
        let down = self.tangent(t).y;
        if down > 0.0 { -1 } else { i32::from(down < 0.0) }
    }
}
