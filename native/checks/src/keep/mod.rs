// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What a copy said and the sync changed: what each layer has to be again. Nothing is changed here; who asks does it.

pub mod aligned;
pub mod carried;
pub mod drawing;
pub mod follow;
pub mod lines;
pub mod out_of_place;
pub mod outermost;
pub mod own_places;
pub mod scale;

use penpot_sync_engine::value::{Map, Shape};

/// A layer with other values. The ones that are a nil go away.
fn with(shape: &mut Shape, values: &Map) {
    for (attribute, value) in values.iter() {
        let Some(attribute) = attribute.as_keyword() else { continue };
        if value.is_nil() {
            shape.remove(attribute);
        } else {
            shape.set(attribute, value.clone());
        }
    }
}
