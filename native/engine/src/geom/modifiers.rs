// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The part of `app.common.types.modifiers` that the sync uses: one resize and one move, in this order.

use super::number::almost_zero;
use super::transform::apply_transform;
use crate::cljs::kw;
use crate::model::tree::is_root;
use crate::refused::{Refused, Result};
use crate::value::{Matrix, Point, Rect, Shape};

#[derive(Clone, Copy, Debug)]
struct Resize {
    by: Point,
    origin: Point,
    transform: Option<Matrix>,
    inverse: Option<Matrix>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Modifiers {
    resize: Option<Resize>,
    moved: Option<Point>,
}

/// The corner and the turn of a layer, which is where a resize starts.
fn resize_of(shape: &Shape, by: Point) -> Result<Option<Resize>> {
    if !by.is_finite() {
        return Err(Refused::new("a layer would be resized by something that is not a number"));
    }
    if almost_zero(by.x - 1.0) && almost_zero(by.y - 1.0) {
        return Ok(None);
    }
    Ok(Some(Resize {
        by,
        origin: first_corner(shape)?,
        transform: shape.get(kw::TRANSFORM).as_matrix(),
        inverse: shape.get(kw::TRANSFORM_INVERSE).as_matrix(),
    }))
}

fn first_corner(shape: &Shape) -> Result<Point> {
    let corner = shape.points().and_then(|points| points.first().copied());
    corner.ok_or_else(|| Refused::new("a layer has no corners"))
}

fn size(shape: &Shape) -> Result<Rect> {
    let measurable = |rect: &Rect| [rect.width, rect.height].iter().all(|side| *side > 0.0 && *side <= 2_147_483_647.0);
    shape
        .selrect()
        .filter(measurable)
        .ok_or_else(|| Refused::new("a layer has a size that cannot be used"))
}

impl Modifiers {
    /// `change-size`: a side that is not given stays.
    pub fn change_size(shape: &Shape, width: Option<f64>, height: Option<f64>) -> Result<Self> {
        let now = size(shape)?;
        let by = Point::new(width.unwrap_or(now.width) / now.width, height.unwrap_or(now.height) / now.height);
        Ok(Self {
            resize: resize_of(shape, by)?,
            moved: None,
        })
    }

    /// The first half of `follow-parent-modifiers` in `app.common.logic.libraries`: what happened to a parent.
    pub fn between(before: &Shape, after: &Shape) -> Result<Self> {
        let (Some(old), Some(new)) = (before.selrect(), after.selrect()) else {
            return Err(Refused::new("a layer has no size"));
        };
        let by = Point::new(
            new.width / super::number::max(0.01, old.width),
            new.height / super::number::max(0.01, old.height),
        );
        let moved = first_corner(after)?.minus(first_corner(before)?);
        Ok(Self {
            resize: resize_of(before, by)?,
            moved: (!moved.almost_zero()).then_some(moved),
        })
    }

    pub fn is_empty(&self) -> bool {
        self.resize.is_none() && self.moved.is_none()
    }

    pub fn only_moves(&self) -> bool {
        self.resize.is_none()
    }

    /// `modifiers->transform`.
    fn matrix(&self) -> Matrix {
        let mut matrix = Matrix::UNIT;
        if let Some(Resize {
            by,
            origin,
            transform,
            inverse,
        }) = self.resize
        {
            let origin = inverse.map_or(origin, |inverse| origin.transform(&inverse));
            let mut resize = Matrix::UNIT;
            if let Some(transform) = transform {
                resize = resize.times(&transform);
            }
            resize = resize
                .times(&Matrix::translation(origin))
                .times(&Matrix::scaling(by))
                .times(&Matrix::translation(origin.negate()));
            if let Some(inverse) = inverse {
                resize = resize.times(&inverse);
            }
            matrix = resize.times(&matrix);
        }
        if let Some(moved) = self.moved {
            matrix = Matrix::translation(moved).times(&matrix);
        }
        matrix
    }

    /// `transform-shape`.
    pub fn apply(&self, shape: &mut Shape) -> Result<()> {
        if self.is_empty() || is_root(shape) {
            return Ok(());
        }
        apply_transform(shape, &self.matrix())
    }
}
