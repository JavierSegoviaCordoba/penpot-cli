// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The place of a group, which is the one of what it has inside: `update-group-selrect` and `update-mask-selrect`.

use std::sync::Arc;

use super::apply_transform;
use super::moving::set_points;
use super::points::{points_center, transform_points};
use crate::cljs::{Keyword, kw};
use crate::refused::{Refused, Result};
use crate::value::{Matrix, Point, Rect, Shape, Value};

const SIZE: [Keyword; 4] = [kw::X, kw::Y, kw::WIDTH, kw::HEIGHT];

fn size(rect: &Rect) -> [f64; 4] {
    [rect.x, rect.y, rect.width, rect.height]
}

/// `update-group-selrect`.
pub fn update_group(group: &mut Shape, children: &[Arc<Shape>]) -> Result<()> {
    let points: Vec<Point> = children.iter().filter_map(|child| child.points()).flatten().collect();
    let center = points_center(&points);
    let transform = group.get(kw::TRANSFORM).as_matrix().unwrap_or(Matrix::UNIT);
    let inverse = group.get(kw::TRANSFORM_INVERSE).as_matrix().unwrap_or(Matrix::UNIT);
    let measured = Rect::of_points(transform_points(&points, Some(center), &inverse));
    let Some(measured) = measured else {
        return Err(Refused::new("the layers of a group have no corners"));
    };
    let points = transform_points(&measured.corners(), Some(center), &transform);
    let back = inverse.around(points_center(&points));
    let Some(selrect) = Rect::of_points(transform_points(&points, None, &back)) else {
        return Err(Refused::new("a group would have a size that is not a number"));
    };
    update_viewbox(group, &selrect);
    group.set(kw::SELRECT, selrect);
    set_points(group, points);
    group.set(kw::FLIP_X, false);
    group.set(kw::FLIP_Y, false);
    apply_transform(group, &Matrix::UNIT)
}

/// `update-group-viewbox`: the one of a drawing that came from an SVG follows the size.
fn update_viewbox(group: &mut Shape, selrect: &Rect) {
    let (Some(before), viewbox) = (group.selrect(), group.get(kw::SVG_VIEWBOX)) else {
        return;
    };
    let deltas: Vec<f64> = size(selrect).into_iter().zip(size(&before)).map(|(new, old)| new - old).collect();
    let viewbox = match viewbox {
        Value::Map(mut viewbox) => {
            let changed = Arc::make_mut(&mut viewbox);
            for (key, delta) in SIZE.into_iter().zip(deltas) {
                let number = changed.get(key).as_number().unwrap_or(0.0);
                changed.set(key, number + delta);
            }
            Value::Map(viewbox)
        }
        Value::Rect(viewbox) => Value::from(Rect {
            x: viewbox.x + deltas[0],
            y: viewbox.y + deltas[1],
            width: viewbox.width + deltas[2],
            height: viewbox.height + deltas[3],
            ..*viewbox
        }),
        _ => return,
    };
    group.set(kw::SVG_VIEWBOX, viewbox);
}

/// `update-mask-selrect`: a mask has the size of its first layer.
pub fn update_mask(group: &mut Shape, mask: &Shape) -> Result<()> {
    let Some(selrect) = mask.selrect() else {
        return Err(Refused::new("the first layer of a mask has no size"));
    };
    for key in [kw::SELRECT, kw::POINTS, kw::FLIP_X, kw::FLIP_Y] {
        group.set(key, mask.get(key));
    }
    for (key, number) in SIZE.into_iter().zip(size(&selrect)) {
        group.set(key, number);
    }
    Ok(())
}
