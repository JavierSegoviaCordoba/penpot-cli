// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The box of a layer after a swap: the size that a person gave, in the place of the new component. From `app.common.logic.libraries`.

use crate::cljs::{Keyword, kw};
use crate::geom::number::close;
use crate::geom::{move_shape, points_center, selrect_of, set_points, transform_content, transform_points};
use crate::path::{extent, read};
use crate::refused::{Refused, Result};
use crate::value::{Matrix, Point, Rect, Shape, Value};

fn rect(shape: &Shape) -> Result<Rect> {
    shape.selrect().ok_or_else(|| Refused::new("a layer of a swap has no size"))
}

fn of_path(shape: &Shape) -> Result<Option<Rect>> {
    Ok(extent(&read(&shape.get(kw::CONTENT))?))
}

fn close_size(one: &Rect, other: &Rect) -> bool {
    close(one.width, other.width) && close(one.height, other.height)
}

/// `equal-geometry?`: the same one wherever it is.
pub fn same_size(shape: &Shape, main: &Shape, attribute: Keyword) -> Result<bool> {
    Ok(match attribute {
        kw::SELRECT => close_size(&rect(shape)?, &rect(main)?),
        kw::POINTS => {
            let from_first = |shape: &Shape| {
                let points = shape.points().unwrap_or_default();
                points.iter().map(|point| point.minus(points[0])).collect::<Vec<_>>()
            };
            let (one, other) = (from_first(shape), from_first(main));
            one.len() == other.len() && one.iter().zip(other).all(|(one, other)| one.close(other))
        }
        kw::CONTENT if shape.kind() == Some(kw::PATH) && !shape.get(kw::CONTENT).is_nil() && !main.get(kw::CONTENT).is_nil() => {
            let sizes = of_path(shape)?.zip(of_path(main)?);
            sizes.is_some_and(|(one, other)| close_size(&one, &other))
        }
        _ => false,
    })
}

/// The selrect or the corners of a layer with another size, from its own corner.
fn box_of(now: &Shape, width: f64, height: f64, attribute: Keyword) -> Result<Value> {
    let Rect { x, y, .. } = rect(now)?;
    let selrect = Rect {
        x,
        y,
        width,
        height,
        x1: x,
        y1: y,
        x2: x + width,
        y2: y + height,
    };
    if attribute == kw::SELRECT {
        return Ok(selrect.into());
    }
    let transform = now.get(kw::TRANSFORM).as_matrix().unwrap_or(Matrix::UNIT);
    let points = transform_points(&selrect.corners(), Some(selrect.center()), &transform);
    Ok(Value::vector(points.into_iter().map(Value::from).collect()))
}

/// `switch-geom-change-value`
pub fn sized(now: &Shape, old: &Shape, attribute: Keyword) -> Result<Value> {
    let Rect { width, height, .. } = rect(old)?;
    box_of(now, width, height, attribute)
}

/// `switch-fixed-layout-geom-change-value`: a side that is fixed in its layout is the one of the new component.
pub fn fixed(old: &Shape, now: &Shape, main: &Shape, attribute: Keyword) -> Result<Value> {
    let (before, after, of_main) = (rect(old)?, rect(now)?, rect(main)?);
    let side = |sizing: Keyword, before: f64, after: f64, of_main: f64| {
        let is_fixed = old.get(sizing).as_keyword() == Some(kw::FIX);
        if is_fixed || of_main != after { after } else { before }
    };
    let width = side(kw::LAYOUT_ITEM_H_SIZING, before.width, after.width, of_main.width);
    let height = side(kw::LAYOUT_ITEM_V_SIZING, before.height, after.height, of_main.height);
    match attribute {
        kw::WIDTH => Ok(width.into()),
        kw::HEIGHT => Ok(height.into()),
        _ => box_of(now, width, height, attribute),
    }
}

/// `switch-path-change-value`: the new drawing, as much bigger as the old one was.
pub fn path_value(old: &Shape, now: &Shape, main: &Shape, attribute: Keyword) -> Result<Value> {
    let missing = || Refused::new("a path of a swap has no points");
    let (before, of_main) = (rect(old)?, rect(main)?);
    let bigger = Matrix::scaling(Point::new(before.width / of_main.width, before.height / of_main.height));
    let content = transform_content(&now.get(kw::CONTENT), &bigger.around(Point::new(0.0, 0.0)))?;
    let points = extent(&read(&content)?).ok_or_else(missing)?.corners();
    let center = points_center(&points);
    let mut shape = now.clone();
    shape.set(kw::CONTENT, content);
    shape.set(kw::SELRECT, selrect_of(&points, center).ok_or_else(missing)?);
    set_points(&mut shape, points);
    let place = of_path(old)?.ok_or_else(missing)?.center().minus(center.minus(points[0]));
    let from = rect(&shape)?.place();
    move_shape(&mut shape, place.minus(from))?;
    Ok(shape.get(attribute))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer(width: f64) -> Shape {
        let rect = Rect::make(10.0, 20.0, width, 30.0);
        let mut shape = Shape::default();
        shape.set(kw::SELRECT, rect);
        set_points(&mut shape, rect.corners());
        shape
    }

    #[test]
    fn a_size_that_is_fixed_is_the_one_of_the_component() {
        let (mut old, now, main) = (layer(50.0), layer(40.0), layer(40.0));
        assert!(!same_size(&old, &main, kw::POINTS).unwrap());
        assert_eq!(fixed(&old, &now, &main, kw::WIDTH).unwrap(), 50.0.into());
        old.set(kw::LAYOUT_ITEM_H_SIZING, kw::FIX);
        assert_eq!(fixed(&old, &now, &main, kw::WIDTH).unwrap(), 40.0.into());
        assert_eq!(sized(&now, &old, kw::SELRECT).unwrap().as_rect().unwrap().x2, 60.0);
    }
}
