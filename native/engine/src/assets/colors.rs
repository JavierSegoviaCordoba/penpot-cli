// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The colours of a library in a layer: `uses-library-colors?`, `uses-library-color?` and `process-shape-colors` of
//! `app.common.types.shape`, with the `sync-colors` of `app.common.types.library`.

use super::colors_set::{self, Change};
use crate::cljs::{Keyword, Uuid, kw};
use crate::refused::{Refused, Result};
use crate::text::{equal, look, node_seq, transform_nodes};
use crate::value::{Shape, Value};

/// The names of what links a colour to its library: its file and its id.
type Link = [Keyword; 2];

const FILL: Link = [kw::FILL_COLOR_REF_FILE, kw::FILL_COLOR_REF_ID];
const STROKE: Link = [kw::STROKE_COLOR_REF_FILE, kw::STROKE_COLOR_REF_ID];
const SHADOW: Link = [kw::REF_FILE, kw::REF_ID];
const GRID: Link = [kw::FILE_ID, kw::ID];

fn itself(item: &Value) -> &Value {
    item
}

fn shadow_color(shadow: &Value) -> &Value {
    look(shadow, kw::COLOR)
}

fn grid_color(grid: &Value) -> &Value {
    look(look(grid, kw::PARAMS), kw::COLOR)
}

/// `uses-library-colors?`: whether the layer uses any colour of the library.
pub fn uses_library_colors(shape: &Shape, library: Uuid) -> bool {
    any_color(shape, library, &|id| !id.is_nil())
}

/// `uses-library-color?`: whether the layer uses that colour of the library.
pub fn uses_library_color(shape: &Shape, library: Uuid, color: Uuid) -> bool {
    any_color(shape, library, &|id| *id == Value::Uuid(color))
}

/// `get-all-colors`, asked for the ones of a library with an id that is right. A grid counts only in a board, and a text only in
/// a layer of text, where any part of it counts.
fn any_color(shape: &Shape, library: Uuid, right: &dyn Fn(&Value) -> bool) -> bool {
    let library = Value::Uuid(library);
    let any = |items: &Value, color: fn(&Value) -> &Value, [file, id]: Link| {
        let linked = |item: &Value| *look(color(item), file) == library && right(look(color(item), id));
        items.items().unwrap_or_default().iter().any(linked)
    };
    let fills = |fills: &Value| match fills {
        Value::Fills(fills) => {
            let linked = |(file, id): (Uuid, Uuid)| Value::Uuid(file) == library && right(&id.into());
            fills.0.iter().filter_map(|fill| fill.reference).any(linked)
        }
        plain => any(plain, itself, FILL),
    };
    let strokes = |strokes: &Value| any(strokes, itself, STROKE);
    let kind = shape.kind();
    fills(&shape.get(kw::FILLS))
        || strokes(&shape.get(kw::STROKES))
        || any(&shape.get(kw::SHADOW), shadow_color, SHADOW)
        || (kind == Some(kw::FRAME) && any(&shape.get(kw::GRIDS), grid_color, GRID))
        || (kind == Some(kw::TEXT) && {
            let content = shape.get(kw::CONTENT);
            let parts = node_seq(&content);
            parts.iter().any(|part| fills(look(part, kw::FILLS)) || strokes(look(part, kw::STROKES)))
        })
}

/// `sync-colors`: the layer with the values that the colours of the library have now, and without the link to the ones that are gone.
/// `colors` is `:colors` of the library.
pub fn sync_colors(shape: &Shape, library: Uuid, colors: &Value) -> Result<Shape> {
    let sync = Sync {
        library: library.into(),
        colors,
    };
    let mut shape = shape.clone();
    for (key, color, link, write) in [
        (kw::FILLS, itself as fn(&Value) -> &Value, FILL, colors_set::fill as Write),
        (kw::STROKES, itself, STROKE, colors_set::stroke),
        (kw::SHADOW, shadow_color, SHADOW, colors_set::shadow),
        (kw::GRIDS, grid_color, GRID, colors_set::grid),
    ] {
        if let Some(new) = sync.items(&shape.get(key), color, link, write)? {
            shape.set(key, new);
        }
    }
    let content = shape.get(kw::CONTENT);
    let new = transform_nodes(&content, &|node| sync.node(node))?;
    if !equal(&content, &new)? {
        shape.set(kw::CONTENT, new);
    }
    Ok(shape)
}

type Write = fn(&Value, usize, Change) -> Result<Value>;

struct Sync<'a> {
    library: Value,
    colors: &'a Value,
}

impl Sync<'_> {
    /// The list with each colour of the library changed by `write`. None when there is none.
    fn items(&self, items: &Value, color: fn(&Value) -> &Value, [file, id]: Link, write: Write) -> Result<Option<Value>> {
        let plain = match items {
            Value::Fills(fills) if fills.0.iter().all(|fill| fill.reference.is_none()) => return Ok(None),
            Value::Fills(fills) => fills.to_plain(),
            // Its things are pairs, or letters, that have no colour.
            Value::Map(_) | Value::Text(_) => return Ok(None),
            plain => plain.clone(),
        };
        let plain = plain
            .items()
            .ok_or_else(|| Refused::new("the fills, strokes, shadows or grids are not a list"))?;
        let mut changed = None;
        for (at, item) in plain.iter().enumerate() {
            let color = color(item);
            if *look(color, file) != self.library {
                continue;
            }
            let change = super::find(self.colors, look(color, id))?.map_or(Change::Detach, Change::Set);
            changed = Some(write(changed.as_ref().unwrap_or(items), at, change)?);
        }
        Ok(changed)
    }

    /// `process-text-node`.
    fn node(&self, node: &Value) -> Result<Option<Value>> {
        let mut changed = None;
        for (key, link, write) in [(kw::FILLS, FILL, colors_set::fill as Write), (kw::STROKES, STROKE, colors_set::stroke)] {
            if let Some(new) = self.items(look(node, key), itself, link, write)? {
                let map = changed.get_or_insert_with(|| node.as_map().cloned().unwrap_or_default());
                map.set(key, new);
            }
        }
        Ok(changed.map(|map| Value::Map(map.into())))
    }
}

#[cfg(test)]
#[path = "colors_tests.rs"]
mod tests;
