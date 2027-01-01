// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The changes that are sent have to give the file that the page has: what is not in them would be lost in silence.

use std::sync::Arc;

use penpot_sync_engine::cljs::{Keyword, hash, kw};
use penpot_sync_engine::value::{Shape, Value};

use crate::design::Design;
use crate::guard::in_order;
use crate::plain::print;

/// How many layers the message has.
const MOST: usize = 5;
/// The fields of the record of a layer, in their order.
const FIELDS: [Keyword; 16] = [
    kw::ID,
    kw::NAME,
    kw::TYPE,
    kw::X,
    kw::Y,
    kw::WIDTH,
    kw::HEIGHT,
    kw::ROTATION,
    kw::SELRECT,
    kw::POINTS,
    kw::TRANSFORM,
    kw::TRANSFORM_INVERSE,
    kw::PARENT_ID,
    kw::FRAME_ID,
    kw::FLIP_X,
    kw::FLIP_Y,
];

fn place(attribute: Keyword) -> (usize, u64) {
    let field = FIELDS.iter().position(|field| *field == attribute).unwrap_or(FIELDS.len());
    (field, hash::walk_order(attribute.hash_code()))
}

/// The attributes of `shape` that are not the ones of `other`. Where the letters of a text are is measured again by who opens it.
fn apart(shape: &Shape, other: Option<&Arc<Shape>>) -> Vec<Keyword> {
    let value = |attribute| other.map_or(Value::Nil, |other| other.get(attribute));
    let attributes = shape.attributes().into_iter().filter(|(attribute, _)| *attribute != kw::POSITION_DATA);
    let mut apart: Vec<_> = attributes
        .filter(|(attribute, now)| *now != value(*attribute))
        .map(|(attribute, _)| attribute)
        .collect();
    apart.sort_by_key(|attribute| place(*attribute));
    apart
}

/// Nil, or what the file `as_it_is` has and the one that its changes `give` does not.
pub fn not_given(give: &Design, as_it_is: &Design) -> Option<String> {
    let mut found = Vec::new();
    'all: for page in as_it_is.pages() {
        let given = give.page(give.id(), page.id);
        for (id, shape) in in_order(page.objects) {
            let other = given.and_then(|objects| objects.get(id));
            if other.is_some_and(|other| Arc::ptr_eq(other, shape)) {
                continue;
            }
            let apart = apart(shape, other);
            if !apart.is_empty() {
                found.push(Value::vector(vec![
                    shape.get(kw::NAME),
                    Value::vector(apart.into_iter().map(Value::Keyword).collect()),
                ]));
            }
            if found.len() == MOST {
                break 'all;
            }
        }
    }
    (!found.is_empty()).then(|| format!("the page has something that its changes do not give: {}", print(&Value::vector(found))))
}
