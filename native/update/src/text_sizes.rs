// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The texts whose size a sync can change: `sync-auto-grow-text-ids-on-page` of `app.main.data.workspace.libraries`.

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::model::{Action, Change, ContainerId, Objects, Operation};
use penpot_sync_engine::value::{Map, Shape, Value};
use rustc_hash::FxHashSet;

/// What does not change the place of any letter.
const COLOURS: [&str; 8] = [
    "fills",
    "fill-color",
    "fill-opacity",
    "fill-color-ref-id",
    "fill-color-ref-file",
    "fill-color-gradient",
    "fill-image",
    "hide-fill-on-export",
];

fn without_colours(node: &Value) -> Value {
    let Some(map) = node.as_map() else {
        return node.clone();
    };
    let mut plain = Map::default();
    for (key, value) in map.iter() {
        let Some(key) = key.as_keyword() else {
            continue;
        };
        if key == kw::CHILDREN {
            let children = value.items().unwrap_or_default().iter().map(without_colours).collect();
            plain.set(key, Value::vector(children));
        } else if !COLOURS.contains(&key.name()) {
            plain.set(key, value.clone());
        }
    }
    Value::Map(plain.into())
}

fn changes_size(before: &Shape, operations: &[Operation]) -> bool {
    let sizes = [kw::GROW_TYPE, kw::WIDTH, kw::HEIGHT, kw::LAYOUT_ITEM_H_SIZING, kw::LAYOUT_ITEM_V_SIZING];
    operations.iter().any(|operation| match operation {
        Operation::Set { attribute, value, .. } => {
            sizes.contains(attribute) || (*attribute == kw::CONTENT && without_colours(&before.get(kw::CONTENT)) != without_colours(value))
        }
        Operation::SetTouched(_) => false,
    })
}

fn grow_type(before: &Shape, operations: &[Operation]) -> Value {
    let said = operations.iter().rev().find_map(|operation| match operation {
        Operation::Set { attribute, value, .. } if *attribute == kw::GROW_TYPE => Some(value.clone()),
        _ => None,
    });
    said.filter(|value| !value.is_nil()).unwrap_or_else(|| before.get(kw::GROW_TYPE))
}

/// `objects`: the page before the changes.
pub fn to_measure(changes: &[Change], page: Uuid, objects: &Objects) -> Vec<Uuid> {
    let mut seen = FxHashSet::default();
    let fixed = Value::from(Keyword::new("fixed"));
    let one = |change: &Change| {
        let Action::Modify { id, operations } = &change.action else {
            return None;
        };
        let before = objects.get(*id).filter(|layer| layer.kind() == Some(kw::TEXT))?;
        let measured = grow_type(before, operations) != fixed && changes_size(before, operations);
        measured.then_some(*id)
    };
    let of_page = changes.iter().filter(|change| change.container == ContainerId::Page(page));
    of_page.filter_map(one).filter(|id| seen.insert(*id)).collect()
}
