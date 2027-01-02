// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The least that a layer can measure inside of a layout: `app.common.geom.shapes.min-size-layout`.

use std::sync::Arc;

use super::bounds_map::BoundsMap;
use super::content::content_bounds;
use super::grid;
use super::layout::Item;
use super::points::{Sides, greatest};
use super::reflow::children_of;
use crate::cljs::kw;
use crate::component::{has_layout, is_absolute};
use crate::geom::{Bounds, own_points};
use crate::model::Objects;
use crate::refused::Result;
use crate::value::Shape;

/// `child-min-width` and `child-min-height` for a flex layout.
pub fn least_size(map: &BoundsMap, shape: &Shape, item: &Item, sides: &Sides) -> Result<(f64, f64)> {
    let grid = has_layout(shape, kw::GRID);
    let width = match item.fills_width {
        true if grid => grid_width(map, shape, item)?,
        true => item.min_width,
        false => sides.width,
    };
    let height = match item.fills_height {
        true if grid => grid_height(map, shape, item)?,
        true => item.min_height,
        false => sides.height,
    };
    Ok((width, height))
}

/// `child-min-width` with `strict?`, for a grid: a board with a flex layout cannot be less than what it has.
pub fn strict_width(map: &BoundsMap, child: &grid::Child) -> Result<f64> {
    let (shape, item) = (child.shape, &child.item);
    if !item.fills_width {
        Ok(Sides::of(&child.bounds).width)
    } else if has_layout(shape, kw::FLEX) {
        Ok(greatest(item.min_width, flex_content(map, shape)?.width))
    } else if has_layout(shape, kw::GRID) {
        grid_width(map, shape, item)
    } else {
        Ok(item.min_width)
    }
}

/// The same with `child-min-height`.
pub fn strict_height(map: &BoundsMap, child: &grid::Child) -> Result<f64> {
    let (shape, item) = (child.shape, &child.item);
    if !item.fills_height {
        Ok(Sides::of(&child.bounds).height)
    } else if has_layout(shape, kw::FLEX) {
        Ok(greatest(item.min_height, flex_content(map, shape)?.height))
    } else if has_layout(shape, kw::GRID) {
        grid_height(map, shape, item)
    } else {
        Ok(item.min_height)
    }
}

fn placed<'a>(objects: &'a Objects, shape: &'a Shape) -> impl Iterator<Item = &'a Arc<Shape>> {
    children_of(objects, shape).filter(|child| !is_absolute(child))
}

fn flex_content(map: &BoundsMap, shape: &Shape) -> Result<Sides> {
    let children: Vec<&Shape> = placed(map.objects(), shape).map(AsRef::as_ref).collect();
    Ok(Sides::of(&content_bounds(map, shape, &children)?))
}

/// The width is measured from where the board is now, and the height from where it was before anything moved.
fn grid_width(map: &BoundsMap, shape: &Shape, item: &Item) -> Result<f64> {
    Ok(greatest(item.min_width, grid_content(map, shape, &map.get(shape.id())?)?.width))
}

fn grid_height(map: &BoundsMap, shape: &Shape, item: &Item) -> Result<f64> {
    Ok(greatest(item.min_height, grid_content(map, shape, &own_points(shape)?)?.height))
}

fn grid_content(map: &BoundsMap, shape: &Shape, bounds: &Bounds) -> Result<Sides> {
    let children = placed(map.objects(), shape).map(|child| grid::Child::new(child, map.get(child.id())?));
    let children = children.collect::<Result<Vec<_>>>()?;
    Ok(Sides::of(&grid::content_bounds(map, shape, bounds, &children, true)?))
}
