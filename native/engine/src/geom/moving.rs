// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `app.common.geom.shapes.transforms/move`.

use std::sync::Arc;

use super::path::move_content;
use crate::cljs::{Keyword, kw};
use crate::refused::Result;
use crate::value::{Point, Rect, Shape, Value};

/// Moves a layer, and only it.
pub fn move_shape(shape: &mut Shape, by: Point) -> Result<()> {
    let finite = |number: f64| if number.is_finite() { number } else { 0.0 };
    let by = Point::new(finite(by.x), finite(by.y));
    if let Some(Rect { x, y, width, height, .. }) = shape.selrect() {
        let moved = |number: f64, by: f64| if number.is_finite() { by + number } else { number };
        shape.set(kw::SELRECT, Rect::make(moved(x, by.x), moved(y, by.y), width, height));
    }
    let points = shape.points().unwrap_or_default();
    set_points(shape, points.into_iter().map(|point| point.plus(by)));
    for (key, by) in [(kw::X, by.x), (kw::Y, by.y)] {
        if let Some(number) = shape.get(key).as_number().filter(|number| number.is_finite()) {
            shape.set(key, number + by);
        }
    }
    let texts = shape.get(kw::POSITION_DATA);
    if !texts.is_nil() {
        shape.set(kw::POSITION_DATA, move_texts(&texts, by));
    }
    if is_path(shape.kind()) {
        shape.set(kw::CONTENT, move_content(&shape.get(kw::CONTENT), by)?);
    }
    Ok(())
}

pub fn is_path(kind: Option<Keyword>) -> bool {
    kind == Some(kw::PATH) || kind == Some(kw::BOOL)
}

pub fn set_points(shape: &mut Shape, points: impl IntoIterator<Item = Point>) {
    shape.set(kw::POINTS, Value::vector(points.into_iter().map(Value::from).collect()));
}

/// `move-position-data` and `transform-position-data`.
pub fn move_texts(texts: &Value, by: Point) -> Value {
    let moved = texts.items().unwrap_or_default().iter().cloned().map(|mut text| {
        if let Value::Map(text) = &mut text {
            let text = Arc::make_mut(text);
            for (key, by) in [(kw::X, by.x), (kw::Y, by.y)] {
                let number = text.get(key).as_number().unwrap_or(0.0);
                text.set(key, number + by);
            }
        }
        text
    });
    Value::vector(moved.collect())
}
