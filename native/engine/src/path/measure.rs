// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `update-geometry` of `app.common.types.path`: the corners and the size of a layer that are the ones of its lines.

use super::{extent, read};
use crate::cljs::kw;
use crate::geom::{path_data, points_center, set_points, transform_content, transform_points};
use crate::refused::{Refused, Result};
use crate::value::{Matrix, Point, Rect, Shape, Value};

/// Gives some lines to a layer, which takes its size from them.
pub fn measure(shape: &mut Shape, content: Value) -> Result<()> {
    let content = path_data(&content)?;
    let transform = flipped(shape, shape.get(kw::TRANSFORM).as_matrix().unwrap_or(Matrix::UNIT));
    let inverse = shape.get(kw::TRANSFORM_INVERSE).as_matrix().unwrap_or(Matrix::UNIT);
    let inverse = flipped(shape, Matrix::UNIT).times(&inverse);
    let no_size = || Refused::new("a path has a size that is not a number");
    let center = match shape.selrect() {
        Some(selrect) => selrect.center(),
        None => extent(&read(&content)?).ok_or_else(no_size)?.center(),
    };
    let base = transform_content(&content, &inverse.around(center))?;
    let points = transform_points(&extent(&read(&base)?).ok_or_else(no_size)?.corners(), Some(center), &transform);
    let straight = transform_points(&points, Some(points_center(&points)), &inverse);
    let selrect = Rect::of_points(straight).ok_or_else(no_size)?;
    shape.set(kw::CONTENT, content);
    set_points(shape, points);
    shape.set(kw::SELRECT, selrect);
    Ok(())
}

/// The turn of a layer with its flips.
pub fn flipped(shape: &Shape, mut matrix: Matrix) -> Matrix {
    for (flip, by) in [(kw::FLIP_X, Point::new(-1.0, 1.0)), (kw::FLIP_Y, Point::new(1.0, -1.0))] {
        if shape.has(flip) {
            matrix = matrix.times(&Matrix::scaling(by));
        }
    }
    matrix
}
