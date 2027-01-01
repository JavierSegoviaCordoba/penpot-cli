// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Maps of a file as ClojureScript walks them.

use penpot_sync_engine::cljs::Keyword;
use penpot_sync_engine::value::{Map, Value};

/// The maps of a list. The fills of a layer are kept in a form of their own.
pub fn maps_of(list: &Value) -> Vec<Value> {
    match list {
        Value::Fills(fills) => maps_of(&fills.to_plain()),
        other => other.items().unwrap_or_default().to_vec(),
    }
}

/// `select-keys`.
pub fn select(map: &Value, keys: &[Keyword]) -> Value {
    let found = |key: &Keyword| Some(((*key).into(), map.as_map()?.find(&(*key).into())?.clone()));
    Value::Map(keys.iter().filter_map(found).collect::<Map>().into())
}

/// `(mapv #(select-keys % keys) list)`.
pub fn pick(list: &Value, keys: &[Keyword]) -> Value {
    Value::vector(maps_of(list).iter().map(|map| select(map, keys)).collect())
}

/// The entries of a map with keywords, in the order of `seq`.
pub fn key_order(map: &Map) -> Vec<(Keyword, Value)> {
    let entries = map.walk().unwrap_or_else(|| map.iter().collect());
    entries
        .into_iter()
        .filter_map(|(key, value)| Some((key.as_keyword()?, value.clone())))
        .collect()
}
