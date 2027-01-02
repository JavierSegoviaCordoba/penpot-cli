// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Components, colours and typographies put back, and the ones that somebody else changed after.

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::value::Value;

use super::{Conflict, change, key};
use crate::delta::quiet::with;
use crate::delta::{BY_ID, Delta, Pair};
use crate::same::{FAR, same};
use crate::state::State;

const OWN: [&str; 9] = [
    "name",
    "path",
    "main-instance-id",
    "main-instance-page",
    "objects",
    "annotation",
    "variant-id",
    "variant-properties",
    "modified-at",
];
const WORDS: [&str; 3] = ["component", "colour", "typography"];

/// What is there of a component, for a change that says `names` of it.
fn said(component: &Value, names: &[&str]) -> Vec<(Keyword, Value)> {
    let there = |key: &Keyword| component.as_map().is_some_and(|component| component.find(&(*key).into()).is_some());
    let keys = names.iter().map(|name| key(name)).filter(there);
    keys.map(|key| (key, component.get(key))).collect()
}

fn with_id(kind: &str, id: Uuid, more: Vec<(Keyword, Value)>) -> Value {
    change(kind, std::iter::once((kw::ID, id.into())).chain(more))
}

/// Equal but for the dates and the layers of a deleted one.
fn nearly(one: &Value, other: &Value) -> bool {
    let alone = |value: &Value| with(value, kw::OBJECTS, Value::Nil);
    !one.is_nil() && !other.is_nil() && same(&alone(one), &alone(other), FAR)
}

impl Delta {
    pub(super) fn conflicts_of_entries(&self, now: &State, conflicts: &mut Vec<Conflict>) {
        for ((key, word), pairs) in BY_ID.into_iter().zip(WORDS).zip(&self.by_id) {
            for (id, Pair { before, after }) in pairs {
                let there = now.entry(key, *id);
                if there == before || there == after || nearly(after, there) || nearly(before, there) {
                    continue;
                }
                let thing = [there, after, before].into_iter().find(|thing| !thing.is_nil()).unwrap_or(there);
                conflicts.push(Conflict::of(*id, thing, format!("somebody changed this {word} after")));
            }
        }
    }

    pub(super) fn back_components(&self, now: &State, changes: &mut Vec<Value>) {
        for (id, Pair { before, after }) in self.components() {
            let all = with_id("mod-component", *id, said(before, &OWN));
            let is_deleted = |component: &Value| component.get(kw::DELETED).truthy();
            if before.is_nil() {
                if !now.entry(kw::COMPONENTS, *id).is_nil() {
                    changes.push(with_id("purge-component", *id, Vec::new()));
                }
                continue;
            }
            if after.is_nil() {
                let but_layers: Vec<&str> = OWN.into_iter().filter(|name| !["objects", "modified-at"].contains(name)).collect();
                changes.push(with_id("add-component", *id, said(before, &but_layers)));
            } else if is_deleted(after) && !is_deleted(before) {
                let page = vec![(kw::PAGE_ID, before.get(kw::MAIN_INSTANCE_PAGE))];
                changes.push(with_id("restore-component", *id, page));
            } else if is_deleted(before) && !is_deleted(after) {
                changes.push(with_id("del-component", *id, Vec::new()));
            }
            changes.push(all);
        }
    }

    /// Colours and typographies.
    pub(super) fn back_entries(&self, now: &State, changes: &mut Vec<Value>) {
        for (key, word, pairs) in [
            (kw::COLORS, kw::COLOR, &self.by_id[1]),
            (kw::TYPOGRAPHIES, kw::TYPOGRAPHY, &self.by_id[2]),
        ] {
            let kind = |does: &str| format!("{does}-{}", word.name());
            for (id, Pair { before, .. }) in pairs {
                let is_there = !now.entry(key, *id).is_nil();
                match (before.is_nil(), is_there) {
                    (true, true) => changes.push(with_id(&kind("del"), *id, Vec::new())),
                    (true, false) => {}
                    (false, true) => changes.push(change(&kind("mod"), [(word, before.clone())])),
                    (false, false) => changes.push(change(&kind("add"), [(word, before.clone())])),
                }
            }
        }
    }
}
