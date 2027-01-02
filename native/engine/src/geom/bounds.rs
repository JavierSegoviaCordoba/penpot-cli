// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `app.common.geom.shapes.points`: the four corners of a layer seen from its parent, that can be turned.

use super::number::{almost_zero, at_least, max, min};
use super::points::{points_with_area, transform_points};
use super::{Modifiers, intersect};
use crate::cljs::kw;
use crate::refused::{Refused, Result};
use crate::value::{Point, Shape};

pub type Bounds = [Point; 4];

/// `get-points-with-area`.
pub fn own_points(shape: &Shape) -> Result<Bounds> {
    let transform = shape.get(kw::TRANSFORM).as_matrix();
    let corners = shape.points().filter(|points| points.len() == 4).zip(shape.selrect());
    let corners = corners.and_then(|(points, selrect)| Bounds::try_from(points_with_area(shape.kind(), points, &selrect, transform)).ok());
    corners.ok_or_else(|| Refused::new("a layer has no corners"))
}

/// `shape->points`.
pub fn bounds_of(shape: &Shape) -> Result<Bounds> {
    let transform = shape.get(kw::TRANSFORM).as_matrix();
    let [a, b, c, d] = own_points(shape)?;
    if transform.is_some_and(|transform| transform.is_unit()) {
        return Ok([a, Point::new(c.x, a.y), c, Point::new(a.x, c.y)]);
    }
    Ok([a, b, c, d])
}

/// `transform-bounds`.
pub fn transform_bounds(bounds: &Bounds, modifiers: &Modifiers) -> Bounds {
    let moved = transform_points(bounds, None, &modifiers.matrix());
    [moved[0], moved[1], moved[2], moved[3]]
}

/// `width-points`.
pub fn width(bounds: &Bounds) -> f64 {
    at_least(0.01, bounds[1].minus(bounds[0]).length())
}

/// `height-points`.
pub fn height(bounds: &Bounds) -> f64 {
    at_least(0.01, bounds[3].minus(bounds[0]).length())
}

/// `axis-aligned?`.
pub fn axis_aligned(bounds: &[Point]) -> bool {
    if bounds.len() != 4 {
        return false;
    }
    let (across, down) = (bounds[1].minus(bounds[0]), bounds[3].minus(bounds[0]));
    almost_zero(across.y) && almost_zero(down.x) && across.x > 0.0 && down.y > 0.0
}

/// `parent-coords-bounds`: the smallest box around the points of one layer, or of several, with the sides of their parent.
pub fn in_parent(child: &[Point], parent: &Bounds) -> Bounds {
    if child.is_empty() {
        return *parent;
    }
    if let Ok(child) = Bounds::try_from(child)
        && axis_aligned(&child)
        && axis_aligned(parent)
    {
        return child;
    }
    let origin = parent[0];
    let (across, down) = (parent[1].minus(origin), parent[3].minus(origin));
    let (mut least, mut most) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for point in child.iter().filter(|point| point.is_finite()) {
        let places = [project(*point, parent, true), project(*point, parent, false)];
        for (axis, place) in places.into_iter().enumerate() {
            least[axis] = min(least[axis], place);
            most[axis] = max(most[axis], place);
        }
    }
    let row = |at: f64| origin.plus(down.scale(at));
    let column = |at: f64| origin.plus(across.scale(at));
    let corner = |x: f64, y: f64| intersect(row(y), row(y).plus(across), column(x), column(x).plus(down));
    [
        corner(least[0], least[1]),
        corner(most[0], least[1]),
        corner(most[0], most[1]),
        corner(least[0], most[1]),
    ]
}

fn project(point: Point, parent: &Bounds, across: bool) -> f64 {
    let (end, other) = if across { (parent[1], parent[3]) } else { (parent[3], parent[1]) };
    along(point, parent[0], end, other.minus(parent[0]))
}

/// `project-t`: how far along a side a point is, going to it in the direction of the other one.
fn along(point: Point, start: Point, end: Point, other: Point) -> f64 {
    let side = end.minus(start);
    let met = intersect(point, point.plus(other), start, end);
    if !almost_zero(side.x) {
        (met.x - start.x) / side.x
    } else if !almost_zero(side.y) {
        (met.y - start.y) / side.y
    } else {
        0.0
    }
}
