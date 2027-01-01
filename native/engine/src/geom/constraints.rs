// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `app.common.geom.shapes.constraints`: how a layer follows its parent when this one changes its size.

use super::bounds::{Bounds, axis_aligned, height, in_parent, transform_bounds, width};
use super::number::{almost_zero, at_least, close, max};
use super::points::points_center;
use super::transform::{selrect_of, transform_of};
use super::{Modifiers, Resize, intersect};
use crate::cljs::{Keyword, Uuid, kw};
use crate::component::{has_any_layout, is_absolute};
use crate::refused::{Refused, Result};
use crate::value::{Matrix, Point, Shape};

#[derive(Clone, Copy, PartialEq)]
enum Axis {
    Across,
    Down,
}

#[derive(Clone, Copy)]
enum Side {
    Start,
    Center,
    End,
}

/// A layer and its parent, before or after.
#[derive(Clone, Copy)]
struct Pair {
    child: Bounds,
    parent: Bounds,
}

/// The constraint of a layer, or the one of its place: `default-constraints-h` and `default-constraints-v`. The side is the first one of the axis.
pub fn constraint_or_default(shape: &Shape, attribute: Keyword, side: Keyword) -> Option<Keyword> {
    match shape.find(attribute) {
        Some(value) => value.as_keyword(),
        None if shape.parent_id() == Some(Uuid::ZERO) => None,
        None if shape.parent_id() == shape.frame_id() => Some(side),
        None => Some(kw::SCALE),
    }
}

/// `calc-child-modifiers`.
pub fn child_modifiers(
    parent: &Shape,
    child: &Shape,
    modifiers: &Modifiers,
    child_bounds: &Bounds,
    parent_bounds: &Bounds,
    parent_after: &Bounds,
) -> Result<Modifiers> {
    let modifiers = modifiers.of_child();
    let arranged = has_any_layout(parent) && !is_absolute(child);
    let (across, down) = if arranged {
        (Some(kw::LEFT), Some(kw::TOP))
    } else {
        (
            constraint_or_default(child, kw::CONSTRAINTS_H, kw::LEFT),
            constraint_or_default(child, kw::CONSTRAINTS_V, kw::TOP),
        )
    };
    let scale = Some(kw::SCALE);
    if across == scale && down == scale {
        return Ok(modifiers);
    }
    let straight = [parent_bounds, child_bounds, parent_after].into_iter().all(|bounds| axis_aligned(bounds));
    let modifiers = if straight && across != scale && down != scale {
        Modifiers::default()
    } else {
        let after = transform_bounds(child_bounds, &modifiers);
        normalize(
            modifiers,
            (across == scale, down == scale),
            child_bounds,
            &after,
            parent_bounds,
            parent_after,
        )?
    };
    if arranged {
        return Ok(modifiers);
    }
    let child_after = if modifiers.is_empty() {
        *child_bounds
    } else {
        transform_bounds(child_bounds, &modifiers)
    };
    let before = Pair {
        child: in_parent(child_bounds, parent_bounds),
        parent: *parent_bounds,
    };
    let after = Pair {
        child: in_parent(&child_after, parent_after),
        parent: *parent_after,
    };
    let across = constraint(across, Axis::Across, before, after)?;
    let down = constraint(down, Axis::Down, before, after)?;
    Ok(modifiers.with(&across).with(&down))
}

/// `normalize-modifiers`: takes back what the resize of the parent deforms. An axis that scales keeps it.
fn normalize(
    modifiers: Modifiers,
    (scale_across, scale_down): (bool, bool),
    child: &Bounds,
    child_after: &Bounds,
    parent: &Bounds,
    parent_after: &Bounds,
) -> Result<Modifiers> {
    let (before, after) = (in_parent(child, parent), in_parent(child_after, parent_after));
    let ratio = |scales: bool, side: fn(&Bounds) -> f64| if scales { 1.0 } else { side(&before) / at_least(0.01, side(&after)) };
    let by = Point::new(ratio(scale_across, width), ratio(scale_down, height));
    modifiers.with_resize(resize_in(&after, by, after[0])?)
}

/// A resize along the sides of a box that can be turned.
fn resize_in(bounds: &Bounds, by: Point, origin: Point) -> Result<Resize> {
    let center = points_center(bounds);
    let selrect = selrect_of(bounds, center).ok_or_else(|| Refused::new("a parent would have a size that is not a number"))?;
    let transform = transform_of(bounds, center, &selrect);
    Ok(Resize {
        by,
        origin,
        transform,
        inverse: transform.as_ref().and_then(Matrix::inverse),
    })
}

/// `constraint-modifier`.
fn constraint(constraint: Option<Keyword>, axis: Axis, before: Pair, after: Pair) -> Result<Modifiers> {
    let moved = |side| Modifiers::default().with_move(displacement(axis, side, before, after));
    match constraint {
        Some(kw::LEFT | kw::TOP) => moved(Side::Start),
        Some(kw::RIGHT | kw::BOTTOM) => moved(Side::End),
        Some(kw::CENTER) => moved(Side::Center),
        Some(kw::LEFTRIGHT | kw::TOPBOTTOM) => fixed(axis, before, after),
        _ => Ok(Modifiers::default()),
    }
}

/// The `:fixed` one: both sides stay at the same distance.
fn fixed(axis: Axis, before: Pair, after: Pair) -> Result<Modifiers> {
    let end = displacement(axis, Side::End, before, after);
    let start = displacement(axis, Side::Start, before, after);
    let last = match axis {
        Axis::Across => after.child[1],
        Axis::Down => after.child[3],
    };
    let now = side_of(axis, &after.child);
    let grown = last.plus(end).minus(after.child[0].plus(start));
    let scale = grown.length() / max(0.01, now.length());
    let by = match axis {
        Axis::Across => Point::new(scale, 1.0),
        Axis::Down => Point::new(1.0, scale),
    };
    Modifiers::default()
        .with_resize(resize_in(&after.parent, by, after.child[0])?)?
        .with_move(start)
}

/// `side-vector`.
fn side_of(axis: Axis, bounds: &Bounds) -> Point {
    match axis {
        Axis::Across => bounds[1].minus(bounds[0]),
        Axis::Down => bounds[3].minus(bounds[0]),
    }
}

/// `displacement`: what a layer moves to be as far from a side of its parent as it was.
fn displacement(axis: Axis, side: Side, before: Pair, after: Pair) -> Point {
    let (was, is) = (to_side(axis, side, before), to_side(axis, side, after));
    let angle_before = was.angle_with(side_of(axis, &before.parent));
    let angle_after = is.angle_with(side_of(axis, &after.parent));
    let sign = if close(angle_before, angle_after) { 1.0 } else { -1.0 };
    let length = sign * was.length();
    if almost_zero(length) {
        return is;
    }
    is.minus(is.unit().scale(length))
}

/// `start-vector`, `end-vector` and `center-vector`: from a corner of the layer to a side of its parent.
fn to_side(axis: Axis, side: Side, pair: Pair) -> Point {
    let ([p0, p1, p2, p3], child) = (pair.parent, pair.child);
    let (corner, direction, from, to) = match (axis, side) {
        (Axis::Across, Side::Start) => (child[3], p1.minus(p0), p0, p3),
        (Axis::Across, Side::End) => (child[1], p1.minus(p0), p1, p2),
        (Axis::Across, Side::Center) => {
            let half = p1.minus(p0).scale(0.5);
            (child[1], p1.minus(p0), p0.plus(half), p3.plus(half))
        }
        (Axis::Down, Side::Start) => (child[0], p3.minus(p0), p0, p1),
        (Axis::Down, Side::End) => (child[2], p3.minus(p0), p2, p3),
        (Axis::Down, Side::Center) => {
            let half = p2.minus(p1).scale(0.5);
            (child[1], p2.minus(p1), p0.plus(half), p1.plus(half))
        }
    };
    intersect(corner, corner.plus(direction), from, to).minus(corner)
}
