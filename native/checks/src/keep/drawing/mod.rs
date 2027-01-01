// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The box of a drawing and its path are kept apart, and Penpot paints the path: whether it is painted where its box is.

mod curve;
mod extremes;

use penpot_sync_engine::cljs::kw;
use penpot_sync_engine::refused::Result;
use penpot_sync_engine::value::{Point, Shape, Value};

pub use extremes::selrect_of;

struct Corner {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

/// Where the drawing begins in its own box, and its size. Nil when there is nothing painted or no box.
fn corner(shape: &Shape) -> Result<Option<Corner>> {
    let content = shape.get(kw::CONTENT);
    let points = shape.points().unwrap_or_default();
    if shape.kind() != Some(kw::PATH) || is_empty(&content) || points.is_empty() {
        return Ok(None);
    }
    let rect = selrect_of(&content)?;
    let least = |of: fn(&Point) -> f64| points.iter().map(of).fold(f64::INFINITY, f64::min);
    Ok(Some(Corner {
        x: rect.x - least(|point| point.x),
        y: rect.y - least(|point| point.y),
        width: rect.width,
        height: rect.height,
    }))
}

fn is_empty(content: &Value) -> bool {
    match content {
        Value::Path(bytes) => bytes.is_empty(),
        other => other.items().is_none_or(<[_]>::is_empty),
    }
}

/// How far the drawing is from its place in its own box, or nil when it is right. `main`: the same layer in the component; its drawing says
/// where it goes.
pub fn drawing_off(shape: &Shape, main: &Shape) -> Result<Option<(f64, f64)>> {
    let (Some(here), Some(there)) = (corner(shape)?, corner(main)?) else {
        return Ok(None);
    };
    let is_small = |length: f64| length.abs() < 0.6;
    let same = is_small(here.width - there.width) && is_small(here.height - there.height);
    // A drawing of another size than in the main: it begins where its box does, as the one of the main.
    let off = if same { (here.x - there.x, here.y - there.y) } else { (here.x, here.y) };
    let known = same || (is_small(there.x) && is_small(there.y));
    Ok((known && (off.0.abs() > 0.02 || off.1.abs() > 0.02)).then_some(off))
}
