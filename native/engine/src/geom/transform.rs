// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `app.common.geom.shapes.transforms/apply-transform`.

use super::moving::{is_path, move_texts, set_points};
use super::number::{hypot, modulo, round_to_zero};
use super::path::transform_content;
use super::points::{points_center, points_with_area, transform_points, transform_selrect};
use crate::cljs::kw;
use crate::refused::{Refused, Result};
use crate::value::{Matrix, Point, Rect, Shape};

/// Changes the place and the size of a layer, keeping its own rotation.
pub fn apply_transform(shape: &mut Shape, matrix: &Matrix) -> Result<()> {
    apply_transform_rotating(shape, matrix, 0.0)
}

/// With the `[:modifiers :rotation]` of a layer: the degrees that it turns more.
pub fn apply_transform_rotating(shape: &mut Shape, matrix: &Matrix, turned: f64) -> Result<()> {
    let (Some(points), Some(selrect)) = (shape.points().filter(|points| points.len() == 4), shape.selrect()) else {
        return Err(Refused::new("a layer has no corners"));
    };
    if matrix.is_move() {
        apply_move(shape, &points, &selrect, matrix)
    } else {
        apply_generic(shape, points, &selrect, matrix, turned)
    }
}

/// The attributes of the size. The ones of a path are not touched.
fn set_size(shape: &mut Shape, matrix: &Matrix, selrect: &Rect) -> Result<()> {
    if is_path(shape.kind()) {
        shape.set(kw::CONTENT, transform_content(&shape.get(kw::CONTENT), matrix)?);
        return Ok(());
    }
    shape.set(kw::X, selrect.x);
    shape.set(kw::Y, selrect.y);
    shape.set(kw::WIDTH, selrect.width);
    shape.set(kw::HEIGHT, selrect.height);
    Ok(())
}

/// `apply-transform-move`.
fn apply_move(shape: &mut Shape, points: &[Point], selrect: &Rect, matrix: &Matrix) -> Result<()> {
    let selrect = transform_selrect(selrect, matrix);
    let texts = shape.get(kw::POSITION_DATA);
    if shape.kind() == Some(kw::TEXT) && !texts.is_nil() {
        shape.set(kw::POSITION_DATA, move_texts(&texts, Point::new(matrix.e, matrix.f)));
    }
    set_size(shape, matrix, &selrect)?;
    shape.set(kw::SELRECT, selrect);
    set_points(shape, transform_points(points, None, matrix));
    Ok(())
}

/// `apply-transform-generic`.
fn apply_generic(shape: &mut Shape, points: Vec<Point>, selrect: &Rect, matrix: &Matrix, turned: f64) -> Result<()> {
    let own = shape.get(kw::TRANSFORM).as_matrix();
    let before = points_with_area(shape.kind(), points, selrect, own);
    let after = transform_points(&before, None, matrix);
    adjust_flips(shape, &before, &after);

    let center = points_center(&after);
    let selrect = selrect_of(&after, center).ok_or_else(|| Refused::new("a layer would have a size that is not a number"))?;
    let transform = transform_of(&after, center, &selrect);
    let pair = transform.and_then(|transform| Some((transform, transform.inverse()?)));
    let (transform, inverse) = pair
        .filter(|(transform, inverse)| transform.is_valid() && inverse.is_valid())
        .unwrap_or_else(|| {
            let inverse = shape.get(kw::TRANSFORM_INVERSE).as_matrix();
            (own.unwrap_or(Matrix::UNIT), inverse.unwrap_or(Matrix::UNIT))
        });
    let rotation = modulo(shape.get(kw::ROTATION).as_number().unwrap_or(0.0) + turned, 360.0);

    set_size(shape, matrix, &selrect)?;
    shape.set(kw::TRANSFORM, transform);
    shape.set(kw::TRANSFORM_INVERSE, inverse);
    shape.set(kw::SELRECT, selrect);
    let points = points_with_area(shape.kind(), after, &selrect, Some(transform));
    set_points(shape, points);
    shape.set(kw::ROTATION, rotation);
    Ok(())
}

/// `adjust-shape-flips`.
fn adjust_flips(shape: &mut Shape, before: &[Point], after: &[Point]) {
    let turned = |corner: usize| before[corner].minus(before[0]).dot(after[corner].minus(after[0])) < 0.0;
    let (x, y) = (turned(1), turned(3));
    if x {
        shape.set(kw::FLIP_X, !shape.has(kw::FLIP_X));
    }
    if y {
        shape.set(kw::FLIP_Y, !shape.has(kw::FLIP_Y));
    }
    if x != y {
        shape.set(kw::ROTATION, -shape.get(kw::ROTATION).as_number().unwrap_or(0.0));
    }
}

/// `calculate-selrect`.
pub fn selrect_of(points: &[Point], center: Point) -> Option<Rect> {
    let [one, two, _, four] = points else { return None };
    let width = hypot(two.x - one.x, two.y - one.y);
    let height = hypot(one.x - four.x, one.y - four.y);
    Rect::around(center, width, height)
}

/// `calculate-transform`.
pub fn transform_of(points: &[Point], center: Point, selrect: &Rect) -> Option<Matrix> {
    let transform = points_matrix(selrect, points)?;
    let transform = Matrix::translation(center.negate()).times(&transform).times(&Matrix::translation(center));
    Some(if transform.is_unit() { Matrix::UNIT } else { transform })
}

/// `transform-points-matrix`: the matrix that takes the rectangle to these corners.
#[allow(clippy::eq_op, reason = "the terms that are always 0 stay, as they are in Penpot")]
fn points_matrix(selrect: &Rect, points: &[Point]) -> Option<Matrix> {
    let [x1, y1, x2, y2] = [selrect.x1, selrect.y1, selrect.x2, selrect.y2].map(round_to_zero);
    let det = ((y1 - y2) * x1 - (y1 - y2) * x2) + (y1 - y1) * x1;
    if det == 0.0 {
        return None;
    }
    let ma = [points[0].x, points[1].x, points[3].x].map(round_to_zero);
    let md = [points[0].y, points[1].y, points[3].y].map(round_to_zero);
    let mb = [
        [(y1 - y2) / det, (y2 - y1) / det, (y1 - y1) / det],
        [(x1 - x2) / det, (x1 - x1) / det, (x2 - x1) / det],
        [(x2 * y2 - x1 * y1) / det, (x1 * y1 - x1 * y2) / det, (x1 * y1 - x2 * y1) / det],
    ];
    let sum = |row: [f64; 3], column: [f64; 3]| row[0] * column[0] + row[1] * column[1] + row[2] * column[2];
    Some(Matrix::new(
        sum(ma, mb[0]),
        sum(md, mb[0]),
        sum(ma, mb[1]),
        sum(md, mb[1]),
        sum(ma, mb[2]),
        sum(md, mb[2]),
    ))
}
