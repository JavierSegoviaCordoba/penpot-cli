// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A part of an ellipse as some curves: `arcToBeziers` of parser.js.

use std::f64::consts::{PI, TAU};

use penpot_sync_engine::geom::sine_cosine;
use penpot_sync_engine::path::Segment;
use penpot_sync_engine::value::Point;

pub struct Arc {
    pub from: Point,
    pub to: Point,
    pub radii: Point,
    /// In degrees.
    pub turn: f64,
    pub is_large: bool,
    pub is_forward: bool,
}

/// The ellipse that goes through both points.
struct Ellipse {
    center: Point,
    radii: Point,
    sin: f64,
    cos: f64,
}

/// `unitVectorAngle`
fn angle(one: Point, two: Point) -> f64 {
    let sign = if one.x * two.y - one.y * two.x < 0.0 { -1.0 } else { 1.0 };
    let dot = (one.x * two.x + one.y * two.y).clamp(-1.0, 1.0);
    sign * libm::acos(dot)
}

/// `getArcCenter`: the center, where the arc starts and how far it goes.
fn center(arc: &Arc, radii: Point, sin: f64, cos: f64) -> (Point, f64, f64) {
    let Arc { from, to, .. } = arc;
    let (across, down) = ((from.x - to.x) / 2.0, (from.y - to.y) / 2.0);
    let half = Point::new(cos * across + sin * down, -sin * across + cos * down);
    let (width, height) = (radii.x * radii.x, radii.y * radii.y);
    let (x, y) = (half.x * half.x, half.y * half.y);
    let rest = (width * height - width * y - height * x).max(0.0) / (width * y + height * x);
    let far = rest.sqrt() * if arc.is_large == arc.is_forward { -1.0 } else { 1.0 };
    let own = Point::new(far * (radii.x / radii.y) * half.y, far * (-radii.y / radii.x) * half.x);
    let center = Point::new(
        cos * own.x - sin * own.y + (from.x + to.x) / 2.0,
        sin * own.x + cos * own.y + (from.y + to.y) / 2.0,
    );
    let first = Point::new((half.x - own.x) / radii.x, (half.y - own.y) / radii.y);
    let last = Point::new((-half.x - own.x) / radii.x, (-half.y - own.y) / radii.y);
    let start = angle(Point::new(1.0, 0.0), first);
    let mut long = angle(first, last);
    if !arc.is_forward && long > 0.0 {
        long -= PI * 2.0;
    }
    if arc.is_forward && long < 0.0 {
        long += PI * 2.0;
    }
    (center, start, long)
}

impl Ellipse {
    /// `processCurve`, of one point.
    fn place(&self, x: f64, y: f64) -> Point {
        let (x, y) = (x * self.radii.x, y * self.radii.y);
        Point::new(
            self.center.x + (self.cos * x - self.sin * y),
            self.center.y + (self.sin * x + self.cos * y),
        )
    }

    /// `approximateUnitArc`
    fn curve(&self, start: f64, long: f64) -> Segment {
        let alpha = (4.0 / 3.0) * libm::tan(long / 4.0);
        let (y1, x1) = sine_cosine(start);
        let (y2, x2) = sine_cosine(start + long);
        Segment::curve(
            self.place(x2, y2),
            self.place(x1 - y1 * alpha, y1 + x1 * alpha),
            self.place(x2 + y2 * alpha, y2 - x2 * alpha),
        )
    }
}

/// One curve for each quarter of the ellipse, at most.
pub fn curves(arc: &Arc) -> Vec<Segment> {
    let turn = (arc.turn * TAU) / 360.0;
    let (sin, cos) = sine_cosine(turn);
    let (across, down) = (arc.from.x - arc.to.x, arc.from.y - arc.to.y);
    let half = Point::new((cos * across) / 2.0 + (sin * down) / 2.0, (-sin * across) / 2.0 + (cos * down) / 2.0);
    if half.x == 0.0 && half.y == 0.0 {
        return Vec::new();
    }
    let Point { x: width, y: height } = arc.radii;
    let short = (half.x * half.x) / (width * width) + (half.y * half.y) / (height * height);
    let by = if short > 1.0 { short.sqrt() } else { 1.0 };
    let radii = Point::new(width * by, height * by);
    let (center, mut start, long) = center(arc, radii, sin, cos);
    let count = (long.abs() / (TAU / 4.0)).ceil().max(1.0);
    let long = long / count;
    let ellipse = Ellipse { center, radii, sin, cos };
    let mut curves = Vec::new();
    for _ in 0..count as usize {
        curves.push(ellipse.curve(start, long));
        start += long;
    }
    curves
}

#[cfg(test)]
mod tests {
    use super::super::lines;

    #[test]
    fn half_a_circle_is_two_curves() {
        let all = lines("M0 0a4 4 0 0 1 8 0").unwrap();
        assert_eq!(all.len(), 3);
        assert!((all[1].to.x - 4.0).abs() < 1e-9 && (all[1].to.y + 4.0).abs() < 1e-9);
        assert!((all[2].to.x - 8.0).abs() < 1e-9 && all[2].to.y.abs() < 1e-9);
    }
}
