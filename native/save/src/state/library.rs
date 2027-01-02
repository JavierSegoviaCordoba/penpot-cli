// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What a file has by id: components, colours and typographies. `app.common.types.library` and `app.common.types.typographies-list`.

use std::sync::Arc;

use anyhow::Result;
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::value::{Map, Value};

use super::apply::id_of;
use super::{State, map_of};

/// Changes the map that is in `key`, which is made when there is none.
pub(super) fn change_in<T>(map: &mut Map, key: impl Into<Value>, change: impl FnOnce(&mut Map) -> T) -> T {
    let key = key.into();
    let mut inside = match map.get(key.clone()) {
        Value::Map(inside) => inside.clone(),
        _ => Arc::default(),
    };
    // With one owner, what is inside is changed in its place.
    map.insert(key.clone(), Value::Nil);
    let done = change(Arc::make_mut(&mut inside));
    map.insert(key, Value::Map(inside));
    done
}

impl State {
    /// Changes one that is there. Nothing happens when it is not.
    pub(super) fn set_entry(&mut self, key: Keyword, id: Uuid, change: impl FnOnce(&mut Map)) {
        if self.entry(key, id).as_map().is_some() {
            change_in(&mut self.data, key, |entries| change_in(entries, id, change));
        }
    }

    pub(super) fn put(&mut self, key: Keyword, entry: &Value, now: i64) -> Result<()> {
        let id = id_of(entry)?;
        let mut entry = map_of(entry)?.clone();
        entry.set(kw::MODIFIED_AT, Value::Date(now));
        change_in(&mut self.data, key, |entries| entries.insert(id.into(), Value::Map(Arc::new(entry))));
        Ok(())
    }

    /// Only when there is one already.
    pub(super) fn replace(&mut self, key: Keyword, entry: &Value, now: i64) -> Result<()> {
        if self.entry(key, id_of(entry)?).is_nil() {
            Ok(())
        } else {
            self.put(key, entry, now)
        }
    }

    pub(super) fn merge(&mut self, key: Keyword, entry: &Value, now: i64) -> Result<()> {
        let attributes = map_of(entry)?;
        self.set_entry(key, id_of(entry)?, |known| {
            attributes.iter().for_each(|(key, value)| known.insert(key.clone(), value.clone()));
            known.set(kw::MODIFIED_AT, Value::Date(now));
        });
        Ok(())
    }

    pub(super) fn take_away(&mut self, key: Keyword, id: Uuid) {
        if self.data.get(key).as_map().is_some() {
            change_in(&mut self.data, key, |entries| entries.remove(&id.into()));
        }
    }
}
