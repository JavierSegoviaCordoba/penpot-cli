// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The place of a main inside of a copy: `reposition-shape` and what follows from it.

use crate::cljs::kw;
use crate::component::touched_group;
use crate::geom::{apply_transform_rotating, move_shape, number};
use crate::refused::{Refused, Result};
use crate::value::{Matrix, Point, Shape};

/// The top left corner.
pub fn corner(shape: &Shape) -> Result<Point> {
    let selrect = shape.selrect().ok_or_else(|| Refused::new("a layer has no size"))?;
    Ok(selrect.place())
}

/// A layer of the component of `from`, as it would be in the one of `to`.
pub fn reposition(shape: &Shape, from: &Shape, to: &Shape) -> Result<Shape> {
    let mut moved = shape.clone();
    move_shape(&mut moved, corner(to)?.minus(corner(from)?))?;
    if !touched_group(to, kw::GEOMETRY_GROUP) {
        return Ok(moved);
    }
    let transform = |shape: &Shape| shape.get(kw::TRANSFORM).as_matrix().unwrap_or(Matrix::UNIT);
    let back = transform(from).inverse();
    let turn = back.map_or(transform(to), |back| transform(to).times(&back));
    if turn.is_unit() {
        return Ok(moved);
    }
    let center = to.selrect().ok_or_else(|| Refused::new("a layer has no size"))?.center();
    let rotation = |shape: &Shape| shape.get(kw::ROTATION).as_number().unwrap_or(0.0);
    let turned = number::modulo(rotation(to) - rotation(from), 360.0);
    apply_transform_rotating(&mut moved, &turn.around(center), turned)?;
    Ok(moved)
}
