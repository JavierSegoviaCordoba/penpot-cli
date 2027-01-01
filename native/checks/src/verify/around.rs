// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Where a layer is, for a person: its board, its copy and its path in it.

use std::sync::Arc;

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::model::{Objects, tree};
use penpot_sync_engine::value::{Shape, Value};

use super::seen::Seen;
use super::{Copy, Fault, Own};
use crate::plain::text;

/// From the layer up. The layer itself may not be one of the page.
fn up(objects: &Objects, id: Uuid) -> impl Iterator<Item = &Arc<Shape>> {
    tree::with_parents(objects, id)
}

/// The names from the copy, that is not said, to the layer.
pub fn path(objects: &Objects, id: Uuid, copy: Uuid) -> String {
    let inside = up(objects, id).take_while(|shape| shape.id() != copy);
    let mut names: Vec<_> = inside.map(|shape| text(&shape.get(kw::NAME))).collect();
    names.reverse();
    names.join(" > ")
}

/// The name of the one of the page where it is.
pub fn board(objects: &Objects, id: Uuid) -> Value {
    let top = up(objects, id).find(|shape| shape.parent_id() == Some(Uuid::ZERO));
    top.map_or(Value::Nil, |top| top.get(kw::NAME))
}

/// The highest layer around it that is of a copy.
fn highest(objects: &Objects, shape: &Arc<Shape>) -> Arc<Shape> {
    let around = up(objects, shape.id()).take_while(|shape| shape.id() != Uuid::ZERO);
    around.filter(|shape| shape.shape_ref().is_some()).last().unwrap_or(shape).clone()
}

/// A fault of what is painted in a layer, said with the whole copy where it is.
pub fn painted(seen: &Seen, shape: &Arc<Shape>, attribute: &str, take: Option<Value>, what: String) -> Fault {
    let copy = highest(seen.objects, shape);
    Fault {
        attribute: Keyword::new(attribute),
        layer: shape.id(),
        page: seen.page.clone(),
        board: board(seen.objects, shape.id()),
        name: path(seen.objects, shape.id(), copy.id()).as_str().into(),
        what,
        own: Some(Own {
            copy: Copy {
                id: copy.id(),
                name: copy.get(kw::NAME),
            },
            want: None,
            take,
        }),
    }
}
