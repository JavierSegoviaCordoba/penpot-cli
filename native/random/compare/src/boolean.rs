// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `src/boolean` of the engine: the outline of layers that are one.

use penpot_sync_engine::apply::boolean::draw;
use penpot_sync_engine::boolean::{cut as cut_by, outline, outline_with, without_closes, without_repeated};
use penpot_sync_engine::cljs::kw;
use penpot_sync_engine::geom::{cube_root, sine_cosine};
use penpot_sync_engine::path::{Command, NO_SIZE, Segment, extent, read, with_previous};
use penpot_sync_engine::refused::Result;
use penpot_sync_engine::value::{Point, Value};

use crate::geometry::{numbers, of_points, of_rect, page};

/// The way of Penpot without its renderer, which is what it has here.
pub fn start() {
    outline_with(outline);
}

pub fn ask(function: &str, args: &[Value]) -> super::Answer {
    Some(match (function, args) {
        ("update-bool-shape", [shapes]) => update(shapes.items().expect("layers")),
        ("sine-cosine", [angle]) => {
            let angle = angle.as_number().expect("an angle");
            let (sine, cosine) = sine_cosine(angle);
            Ok(numbers([sine, cosine, cube_root(angle.abs()).copysign(angle)]))
        }
        ("cut", [one, other]) => cut(one, other),
        ("without-repeated", [lines]) => Ok(plain(&without_repeated(segments(lines)))),
        _ => return None,
    })
}

/// Each line with the place where the one before it ended.
fn plain(content: &[Segment]) -> Value {
    let plain = content.iter().map(|segment| {
        let [one, two] = segment.handles;
        let command = ["move-to", "line-to", "curve-to"][segment.command as usize - 1];
        let known = |known: bool, number: f64| if known { number.into() } else { Value::Nil };
        let is_curve = segment.command == Command::Curve;
        let handles = [one.x, one.y, two.x, two.y].map(|number| known(is_curve, number));
        let from = [segment.from.x, segment.from.y].map(|number| known(segment.command != Command::Move, number));
        let to = [segment.to.x, segment.to.y].map(Value::from);
        Value::vector(std::iter::once(Value::text(command)).chain(from).chain(to).chain(handles).collect())
    });
    Value::vector(plain.collect())
}

fn segments(lines: &Value) -> Vec<Segment> {
    let segment = |line: &Value| {
        let numbers: Vec<f64> = line.items().expect("a line").iter().filter_map(Value::as_number).collect();
        Segment {
            from: Point::new(numbers[0], numbers[1]),
            ..Segment::line(Point::new(numbers[2], numbers[3]))
        }
    };
    lines.items().expect("lines").iter().map(segment).collect()
}

fn cut(one: &Value, other: &Value) -> Result<Value> {
    let (one, other) = (without_closes(&read(one)?), without_closes(&read(other)?));
    let (one, other) = (with_previous(one, None), with_previous(other, None));
    let (in_one, in_other) = (
        cut_by(&one, &other, extent(&other).unwrap_or(NO_SIZE))?,
        cut_by(&other, &one, extent(&one).unwrap_or(NO_SIZE))?,
    );
    Ok(Value::vector(vec![plain(&in_one), plain(&in_other)]))
}

fn update(shapes: &[Value]) -> Result<Value> {
    let (objects, ids) = page(shapes)?;
    let mut boolean = objects.get(ids[0]).expect("a boolean").as_ref().clone();
    draw(&mut boolean, &objects)?;
    Ok(Value::vector(vec![
        boolean.get(kw::CONTENT),
        of_points(&boolean.points().unwrap_or_default()),
        of_rect(&boolean.selrect().expect("a size")),
    ]))
}
