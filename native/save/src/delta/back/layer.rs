// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! One layer with what a write changed in it put back.

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::value::Value;

use super::{change, list, plugin_data};
use crate::delta::Pair;
use crate::delta::quiet::{keys, with};
use crate::same::{FAR, as_saved, same};

/// The layer `now` with what went from before to after put back, and the attributes that somebody else changed.
pub fn back(pair: &Pair, now: &Value) -> (Value, Vec<Keyword>) {
    let (mut target, mut odd) = (now.clone(), Vec::new());
    for key in union(&pair.before, &pair.after) {
        let (old, new, there) = (pair.before.get(key), pair.after.get(key), now.get(key));
        if old == new || there == old {
        } else if there == new || key == kw::POSITION_DATA || as_saved(&there, &new, FAR) {
            // Nobody touched it: the very same value comes back.
            target = with(&target, key, old);
        } else if !old.is_nil() && !there.is_nil() && same(&there, &old, FAR) {
        } else if key == kw::PLUGIN_DATA {
            let (data, theirs) = plugin_data::back(&old, &new, &there, None);
            target = with(&target, key, data);
            if !theirs.is_empty() {
                odd.push(key);
            }
        } else if key == kw::SHAPES
            && let (Some(old), Some(new), Some(there)) = (old.items(), new.items(), there.items())
            && let Some(children) = list::back(old, new, there)
        {
            target = with(&target, key, Value::vector(children));
        } else {
            odd.push(key);
        }
    }
    (target, odd)
}

/// The keys of both, each one once.
pub fn union(one: &Value, other: &Value) -> Vec<Keyword> {
    let mut all = keys(one);
    let more: Vec<Keyword> = keys(other).into_iter().filter(|key| !all.contains(key)).collect();
    all.extend(more);
    all
}

/// The change that leaves a layer as `to`, or nothing when it is so already.
pub fn sets(page: Uuid, id: Uuid, from: &Value, to: &Value) -> Option<Value> {
    let set = |key: Keyword| {
        Value::map([
            (kw::TYPE, kw::SET.into()),
            (kw::ATTR, key.into()),
            (kw::VAL, to.get(key)),
            (kw::IGNORE_TOUCHED, true.into()),
            (kw::IGNORE_GEOMETRY, true.into()),
        ])
    };
    let odd = union(from, to).into_iter().filter(|key| from.get(*key) != to.get(*key));
    let operations: Vec<Value> = odd.map(set).collect();
    let said = || {
        [
            (kw::ID, id.into()),
            (kw::PAGE_ID, page.into()),
            (kw::OPERATIONS, Value::vector(operations.clone())),
        ]
    };
    (!operations.is_empty()).then(|| change("mod-obj", said()))
}
