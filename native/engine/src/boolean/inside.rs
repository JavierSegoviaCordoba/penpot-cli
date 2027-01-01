// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What is inside of a path, over its lines or over the ones of another one.

use super::subpaths::{close_subpaths, subpaths};
use crate::geom::direction;
use crate::geom::number::almost_zero;
use crate::path::{Command, Curve, Line, Segment, in_reach, place_in_line, same};
use crate::refused::{Refused, Result};
use crate::value::{Point, Rect};

/// A path as `contains-segment?` needs it: its lines, its rectangle and `content->geom-data`.
pub struct Region<'a> {
    content: &'a [Segment],
    around: Rect,
    closed: Vec<(Segment, Rect)>,
}

impl<'a> Region<'a> {
    pub fn new(content: &'a [Segment], around: Rect) -> Result<Self> {
        let closed = subpaths(&close_subpaths(content)).into_iter().flat_map(|subpath| subpath.data);
        let measured = closed.filter(is_drawn).map(|segment| {
            let around = match segment.command {
                Command::Line => Rect::of_points([segment.from, segment.to]),
                _ => segment.as_curve().extent(),
            };
            Ok((segment, around.ok_or_else(|| Refused::new("a line has a size that is not a number"))?))
        });
        Ok(Self {
            content,
            around,
            closed: measured.collect::<Result<_>>()?,
        })
    }

    /// `contains-segment?`: whether the middle of a line is inside or at the border.
    pub fn has(&self, segment: &Segment) -> bool {
        let point = middle(segment);
        self.around.has(point) && (self.surrounds(point) || self.content.iter().any(|segment| at_border(segment, point)))
    }

    /// `is-point-in-geom-data?`: a ray to the right goes through more lines in one way than in the other one.
    fn surrounds(&self, point: Point) -> bool {
        let ray = Line {
            from: point,
            to: Point::new(point.x + 1.0, point.y),
        };
        let reached = self.closed.iter().filter(|(_, around)| {
            (point.y > around.y1 || almost_zero(point.y - around.y1)) && (point.y < around.y2 || almost_zero(point.y - around.y2))
        });
        let winding = reached.map(|(segment, _)| match segment.command {
            Command::Line => through_line(&ray, &segment.as_line()),
            _ => through_curve(&ray, &segment.as_curve()),
        });
        winding.sum::<i32>() != 0
    }
}

pub fn is_drawn(segment: &Segment) -> bool {
    matches!(segment.command, Command::Line | Command::Curve)
}

fn middle(segment: &Segment) -> Point {
    match segment.command {
        Command::Line => segment.as_line().at(0.5),
        _ => segment.as_curve().at(0.5),
    }
}

/// `is-point-in-border?`.
fn at_border(segment: &Segment, point: Point) -> bool {
    match segment.command {
        Command::Line => segment.as_line().has(point),
        Command::Curve => segment.as_curve().has(point),
        _ => false,
    }
}

/// `ray-line-intersect`: a corner right at the ray goes down a little.
fn through_line(ray: &Line, line: &Line) -> i32 {
    let lowered = |point: Point| {
        if same(point.y, ray.from.y) {
            Point::new(point.x, point.y + 10.0)
        } else {
            point
        }
    };
    let moved = Line {
        from: lowered(line.from),
        to: lowered(line.to),
    };
    match ray.crossing(&moved) {
        Some((on_ray, on_line)) if on_ray > 0.0 && in_reach(on_line) => line.winding(on_line),
        _ => 0,
    }
}

/// `ray-curve-intersect`: where the curve is flat does not count.
fn through_curve(ray: &Line, curve: &Curve) -> i32 {
    let counted = curve.crossing(ray).filter(|t| {
        let tangent = curve.tangent(*t);
        let angle = direction(tangent.y, tangent.x);
        place_in_line(ray, curve.at(*t)) > 0.0 && (angle - 180.0).abs() > 0.01 && angle.abs() > 0.01
    });
    counted.map(|t| curve.winding(t)).sum()
}

/// `overlap-segment?`: whether a line is the same as one of some others, in any of the two ways.
pub fn is_over(segment: &Segment, others: &[Segment]) -> bool {
    let near = |a: Point, b: Point| a.distance(b) < 0.1;
    others.iter().filter(|other| other.command == segment.command).any(|other| {
        let ([h1, h2], [o1, o2]) = (segment.handles, other.handles);
        let curved = segment.command == Command::Curve;
        (near(segment.from, other.from) && near(segment.to, other.to) && (!curved || near(h1, o1) && near(h2, o2)))
            || (near(segment.from, other.to) && near(segment.to, other.from) && (!curved || near(h1, o2) && near(h2, o1)))
    })
}
