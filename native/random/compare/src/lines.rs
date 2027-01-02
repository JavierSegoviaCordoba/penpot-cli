// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `src/geom/path.rs` and `src/path` of the engine: the lines of a path, in its two forms.

use penpot_sync_engine::cljs::kw;
use penpot_sync_engine::geom::{content_close, move_content, path_data, transform_content};
use penpot_sync_engine::path::measure;
use penpot_sync_engine::refused::Result;
use penpot_sync_engine::text::equal;
use penpot_sync_engine::value::{Matrix, Point, Shape, Value};

use crate::geometry::{numbers, of_points};

pub fn ask(function: &str, args: &[Value]) -> super::Answer {
    Some(match (function, args) {
        ("path-data", [content]) => path_data(content),
        ("transform-content", [content, matrix]) => transform_content(content, &of_matrix(matrix)),
        ("move-content", [content, x, y]) => move_content(content, Point::new(number(x), number(y))),
        ("content-close?", [one, other]) => content_close(one, other).map(Value::Bool),
        ("same-content?", [one, other]) => equal(one, other).map(Value::Bool),
        ("update-geometry", [content, turned]) => measured(content, turned.truthy()),
        _ => return None,
    })
}

fn number(value: &Value) -> f64 {
    value.as_number().expect("a number")
}

fn of_matrix(value: &Value) -> Matrix {
    let given: Vec<f64> = value.items().expect("a matrix").iter().map(number).collect();
    let [a, b, c, d, e, f] = given.try_into().expect("six numbers");
    Matrix { a, b, c, d, e, f }
}

fn measured(content: &Value, turned: bool) -> Result<Value> {
    let mut shape = Shape::default();
    shape.set(kw::TYPE, kw::PATH);
    if turned {
        shape.set(kw::FLIP_X, true);
    }
    measure(&mut shape, content.clone())?;
    let selrect = shape.selrect().expect("a size");
    Ok(Value::vector(vec![
        shape.get(kw::CONTENT),
        of_points(&shape.points().expect("its corners")),
        numbers([selrect.x, selrect.y, selrect.width, selrect.height]),
    ]))
}
