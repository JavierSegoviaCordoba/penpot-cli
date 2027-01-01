// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `app.common.geom.shapes.common`: the four corners of a layer.

use super::number::{almost_zero, max, min};
use crate::cljs::{Keyword, kw};
use crate::value::{Matrix, Point, Rect};

/// `points->center`.
pub fn points_center(points: &[Point]) -> Point {
    let over = |number: fn(&Point) -> f64, pick: fn(f64, f64) -> f64, from: f64| points.iter().map(number).fold(from, pick);
    Point::new(
        (over(|p| p.x, min, f64::INFINITY) + over(|p| p.x, max, f64::NEG_INFINITY)) / 2.0,
        (over(|p| p.y, min, f64::INFINITY) + over(|p| p.y, max, f64::NEG_INFINITY)) / 2.0,
    )
}

/// `transform-points`.
pub fn transform_points(points: &[Point], center: Option<Point>, matrix: &Matrix) -> Vec<Point> {
    let before = center.map_or(Matrix::UNIT, Matrix::translation);
    let after = center.map_or(Matrix::UNIT, |center| Matrix::translation(center.negate()));
    let matrix = before.times(matrix).times(&after);
    points.iter().map(|point| point.transform(&matrix)).collect()
}

/// `transform-selrect`.
pub fn transform_selrect(selrect: &Rect, matrix: &Matrix) -> Rect {
    let corner = |x, y| Point::new(x, y).transform(matrix);
    Rect::of_corners(corner(selrect.x1, selrect.y1), corner(selrect.x2, selrect.y2))
}

/// `flat-points?`.
fn flat(points: &[Point]) -> bool {
    let (one, three) = (points[1].minus(points[0]), points[3].minus(points[0]));
    almost_zero(points[0].distance(points[1])) || almost_zero(points[0].distance(points[3])) || almost_zero(one.x * three.y - one.y * three.x)
}

/// `get-points-with-area`: a layer squashed until it is flat takes the corners of its rectangle.
pub fn points_with_area(kind: Option<Keyword>, points: Vec<Point>, selrect: &Rect, transform: Option<Matrix>) -> Vec<Point> {
    let can_be_flat = [kw::PATH, kw::BOOL, kw::GROUP].map(Some).contains(&kind);
    if can_be_flat || !flat(&points) {
        return points;
    }
    transform_points(&selrect.corners(), Some(selrect.center()), &transform.unwrap_or(Matrix::UNIT))
}
