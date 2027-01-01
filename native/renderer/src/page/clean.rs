// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The renderer counts with 32 bits, so a box of 143 comes back as 142.99998, and a paragraph is broken into lines in the whole part of its width: a text
//! that needs 142.46 would have two lines. What is a whole number but for that is written as the whole number. From `penpot-cli.numbers`.

use penpot_sync_engine::cljs::{Keyword, js, kw};
use penpot_sync_engine::value::{Point, Rect, Shape, Value};

const HAIR: f64 = 0.001;

fn clean(number: f64) -> f64 {
    let whole = js::round(number);
    if whole != number && (number - whole).abs() < HAIR {
        whole
    } else {
        number
    }
}

/// `None` when it has nothing to change. A turned layer stays as it is.
pub fn clean_layer(layer: &Shape) -> Option<Shape> {
    let rect = layer.selrect()?;
    if layer.get(kw::TRANSFORM).as_matrix().is_some_and(|transform| !transform.is_unit()) {
        return None;
    }
    let mut cleaned = layer.clone();
    let mut changes = false;
    for key in [kw::X, kw::Y, kw::WIDTH, kw::HEIGHT] {
        changes |= clean_in(&mut cleaned, key);
    }
    let [x, y, width, height, x1, y1, x2, y2] = rect.numbers().map(clean);
    let whole = Rect {
        x,
        y,
        width,
        height,
        x1,
        y1,
        x2,
        y2,
    };
    if whole != rect {
        cleaned.set(kw::SELRECT, whole);
        changes = true;
    }
    let points = layer.points().unwrap_or_default();
    let whole: Vec<Point> = points.iter().map(|point| Point::new(clean(point.x), clean(point.y))).collect();
    if whole != points {
        cleaned.set(kw::POINTS, Value::vector(whole.into_iter().map(Value::from).collect()));
        changes = true;
    }
    changes.then_some(cleaned)
}

fn clean_in(layer: &mut Shape, key: Keyword) -> bool {
    let Some(number) = layer.get(key).as_number() else { return false };
    let whole = clean(number);
    if whole != number {
        layer.set(key, whole);
    }
    whole != number
}

/// Whether the width of a text is a hair under a whole number.
pub fn is_hair_under(width: f64) -> bool {
    let whole = js::round(width);
    width < whole && whole - width < HAIR
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer(width: f64) -> Shape {
        let rect = Rect {
            x: 10.0,
            y: 20.5,
            width,
            height: 7.0,
            x1: 10.0,
            y1: 20.5,
            x2: 10.0 + width,
            y2: 27.5,
        };
        [(kw::WIDTH, Value::from(width)), (kw::SELRECT, rect.into())].into_iter().collect()
    }

    #[test]
    fn a_hair_is_not_a_size() {
        let cleaned = clean_layer(&layer(142.999_98)).unwrap();
        assert_eq!(cleaned.get(kw::WIDTH).as_number(), Some(143.0));
        assert_eq!(cleaned.selrect().map(|rect| [rect.width, rect.x2, rect.y]), Some([143.0, 153.0, 20.5]));
        assert!(clean_layer(&layer(142.99)).is_none());
        assert!(clean_layer(&layer(143.0)).is_none());
        assert!(is_hair_under(142.999_98) && !is_hair_under(143.000_01) && !is_hair_under(143.0));
    }

    #[test]
    fn a_turned_layer_stays() {
        let mut layer = layer(142.999_98);
        layer.set(kw::TRANSFORM, penpot_sync_engine::value::Matrix::new(0.0, 1.0, -1.0, 0.0, 0.0, 0.0));
        assert!(clean_layer(&layer).is_none());
    }
}
