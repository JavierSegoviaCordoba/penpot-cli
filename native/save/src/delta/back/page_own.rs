// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What a page has that is not its layers, put back.

use std::sync::Arc;

use penpot_sync_engine::cljs::{Keyword, kw};
use penpot_sync_engine::value::{Map, Value};

use super::{change, key, plugin_data};
use crate::delta::Pair;
use crate::state::Page;

/// What one change says of all of them.
const TOGETHER: [&str; 5] = ["name", "background", "background-token", "pixel-grid-color", "pixel-grid-opacity"];

pub fn back(now: &Page, own: &Pair, changes: &mut Vec<Value>) {
    let odd = TOGETHER.map(key).into_iter().filter(|key| own.before.get(*key) != own.after.get(*key));
    let odd: Vec<_> = odd.map(|key| (key, own.before.get(key))).collect();
    if !odd.is_empty() {
        changes.push(change("mod-page", odd.into_iter().chain([(kw::ID, now.id.into())])));
    }
    let data = now.own.get(kw::PLUGIN_DATA);
    let (target, _) = plugin_data::back(&own.before.get(kw::PLUGIN_DATA), &own.after.get(kw::PLUGIN_DATA), data, None);
    let place = [(key("object-type"), kw::PAGE.into()), (key("object-id"), now.id.into())];
    changes.extend(plugin_data::changes(&place, data, &target));
    changes.extend(each(now, own, "flows", "set-flow", kw::ID));
    changes.extend(each(now, own, "guides", "set-guide", kw::ID));
    changes.extend(each(now, own, "default-grids", "set-default-grid", key("grid-type")));
}

/// One change for each flow, guide or grid that changed.
fn each(now: &Page, own: &Pair, list: &str, kind: &str, named_by: Keyword) -> Vec<Value> {
    let entries = |value: &Value| match value.get(key(list)) {
        Value::Map(map) => map,
        _ => Arc::<Map>::default(),
    };
    let (old, new) = (entries(&own.before), entries(&own.after));
    let lost = old.iter().filter(|(name, _)| new.find(name).is_none());
    let names = new.iter().chain(lost).map(|(name, _)| name);
    let changed = names.filter(|name| old.find(name) != new.find(name));
    let of_one = |name: &Value| {
        let said = [
            (kw::PAGE_ID, now.id.into()),
            (named_by, name.clone()),
            (kw::PARAMS, old.get(name.clone()).clone()),
        ];
        change(kind, said)
    };
    changed.map(of_one).collect()
}
