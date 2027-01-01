// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `update-stroke-width-side` and `update-stroke-color`. Both write only the first stroke, and make one when there is none.

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::refused::{Refused, Result};
use penpot_sync_engine::value::{Map, Shape, Value};

use super::action::Action;
use super::edit::{from_map, map_of, put};
use super::page::Page;
use crate::color::Color;
use crate::order::Attributes;

/// `stroke-style-attrs`: what stays of a stroke when its colour changes.
const STYLE: [&str; 12] = [
    "stroke-style",
    "stroke-alignment",
    "stroke-width",
    "stroke-dash",
    "stroke-gap",
    "stroke-width-top",
    "stroke-width-right",
    "stroke-width-bottom",
    "stroke-width-left",
    "stroke-cap-start",
    "stroke-cap-end",
    "hidden",
];

fn strokes_of(shape: &Shape) -> Result<Vec<Value>> {
    match shape.get(kw::STROKES) {
        Value::Nil => Ok(Vec::new()),
        Value::Vector(strokes) => Ok(strokes.to_vec()),
        _ => Err(Refused::new("the strokes of a layer are not a vector")),
    }
}

fn with_first(mut strokes: Vec<Value>, stroke: Map) -> Value {
    let stroke = from_map(stroke);
    match strokes.first_mut() {
        Some(first) => *first = stroke,
        None => strokes.push(stroke),
    }
    Value::vector(strokes)
}

/// `default-stroke` of common/src/app/common/types/stroke.cljc.
fn default_stroke() -> Map {
    let mut stroke = Map::default();
    stroke.set(Keyword::new("stroke-alignment"), Keyword::new("inner"));
    stroke.set(Keyword::new("stroke-style"), Keyword::new("solid"));
    stroke.set(Keyword::new("stroke-color"), "#000000");
    stroke.set(Keyword::new("stroke-opacity"), 1.0);
    stroke.set(kw::STROKE_WIDTH, 1.0);
    stroke
}

pub fn width(page: &mut Page, value: Option<f64>, ids: &[Uuid], attributes: &Attributes) -> Result<()> {
    let Some(value) = value else { return Ok(()) };
    let sides = Action::StrokeWidth.attributes();
    page.edit_and_measure(ids, |shape| {
        let strokes = strokes_of(shape)?;
        let old = strokes.first().filter(|stroke| !stroke.is_nil());
        let base = match old.map(|stroke| stroke.get(kw::STROKE_WIDTH)) {
            Some(width) if width.truthy() => width,
            _ => 0.0.into(),
        };
        let mut stroke = old.map_or_else(default_stroke, map_of);
        for side in &sides {
            let now = stroke.get(*side).clone();
            let width = if attributes.has(*side) {
                value.into()
            } else if now.is_nil() {
                base.clone()
            } else {
                now
            };
            stroke.set(*side, width);
        }
        let top = stroke.get(sides[0]).clone();
        stroke.set(kw::STROKE_WIDTH, top);
        Ok(put(shape, kw::STROKES, with_first(strokes, stroke)))
    })
}

pub fn color(page: &mut Page, color: Color, ids: &[Uuid]) -> Result<()> {
    let hex = color.to_hex();
    page.edit(ids, |shape| {
        let strokes = strokes_of(shape)?;
        let old = strokes.first().map(map_of).unwrap_or_default();
        let mut stroke = Map::default();
        for key in STYLE.map(Keyword::new) {
            // Without the width, the style or the place of the line, Penpot takes its own.
            let value = match (key.name(), old.get(key)) {
                ("stroke-width", Value::Nil) => 1.0.into(),
                ("stroke-style", Value::Nil) => Keyword::new("solid").into(),
                ("stroke-alignment", Value::Nil) => Keyword::new("inner").into(),
                (_, Value::Nil) => continue,
                (_, value) => value.clone(),
            };
            stroke.set(key, value);
        }
        stroke.set(Keyword::new("stroke-color"), &*hex);
        stroke.set(Keyword::new("stroke-opacity"), color.alpha);
        Ok(put(shape, kw::STROKES, with_first(strokes, stroke)))
    })
}
