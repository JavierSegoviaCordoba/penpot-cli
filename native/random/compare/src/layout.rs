// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `src/flex` of the engine: the boards with a flex layout or a grid, when some of their layers change.

use penpot_sync_engine::flex::follow;
use penpot_sync_engine::geom::Tree;
use penpot_sync_engine::refused::Result;
use penpot_sync_engine::value::Value;

use super::geometry::{matrices, modifiers, page};

pub fn ask(function: &str, args: &[Value]) -> super::Answer {
    match (function, args) {
        ("set-layout-modifiers", [shapes, changes]) => Some(change(shapes.items().expect("layers"), changes)),
        _ => None,
    }
}

fn change(shapes: &[Value], changes: &Value) -> Result<Value> {
    let (objects, ids) = page(shapes)?;
    let changes = changes.as_map().expect("the changes").iter();
    let tree = changes.map(|(at, steps)| Ok((ids[at.as_number().expect("a place") as usize], modifiers(steps)?)));
    Ok(matrices(&follow(&objects, tree.collect::<Result<Tree>>()?)?, &ids))
}
