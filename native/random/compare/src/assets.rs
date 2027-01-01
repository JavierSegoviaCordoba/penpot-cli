// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `src/assets` of the engine.

use penpot_sync_engine::assets::{colors, typographies};
use penpot_sync_engine::cljs::{Keyword, kw};
use penpot_sync_engine::value::{Fill, Paint, Shape, Value};

/// What `sync-colors` can change in a layer.
const PARTS: [Keyword; 5] = [kw::FILLS, kw::STROKES, kw::SHADOW, kw::GRIDS, kw::CONTENT];

pub fn ask(function: &str, args: &[Value]) -> super::Answer {
    let [Value::Shape(shape), Value::Uuid(library), third] = args else {
        return None;
    };
    let id = || third.as_uuid().expect("an id");
    Some(match function {
        "uses-library-colors?" => Ok(colors::uses_library_colors(shape, *library).into()),
        "uses-library-color?" => Ok(colors::uses_library_color(shape, *library, id()).into()),
        "sync-colors" => colors::sync_colors(shape, *library, third).map(|new| seen(shape, &new)),
        "uses-library-typographies?" => Ok(typographies::uses_library_typographies(shape, *library).into()),
        "uses-library-typography?" => Ok(typographies::uses_library_typography(shape, *library, id()).into()),
        "sync-typographies" => typographies::sync_content(&shape.get(kw::CONTENT), third).map(|new| new.unwrap_or_else(|| "same".into())),
        _ => return None,
    })
}

/// What can change, whether each thing is there, whether the rest is as before, and the opacities of the fills.
fn seen(before: &Shape, after: &Shape) -> Value {
    let rest = |shape: &Shape| {
        let mut shape = shape.clone();
        PARTS.iter().for_each(|key| shape.remove(*key));
        shape
    };
    Value::vector(vec![
        Value::vector(PARTS.iter().map(|key| after.get(*key)).collect()),
        Value::vector(PARTS.iter().map(|key| after.find(*key).is_some().into()).collect()),
        (rest(before) == rest(after)).into(),
        opacities(&after.get(kw::FILLS)),
    ])
}

/// The bytes of the opacities, that are not all the same after writing them.
fn opacities(fills: &Value) -> Value {
    let Value::Fills(fills) = fills else { return Value::Nil };
    let of_fill = |fill: &Fill| match &fill.paint {
        Paint::Solid(color) => vec![color >> 24],
        Paint::Image(image) => vec![image.alpha.into()],
        Paint::Gradient(gradient) => std::iter::once(gradient.alpha.into())
            .chain(gradient.stops.iter().map(|stop| stop.color >> 24))
            .collect(),
    };
    let numbers = |fill: &Fill| Value::vector(of_fill(fill).into_iter().map(|byte| f64::from(byte).into()).collect());
    Value::vector(fills.0.iter().map(numbers).collect())
}
