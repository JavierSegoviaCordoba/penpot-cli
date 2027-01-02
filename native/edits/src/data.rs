// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What a file says apart from its layers: its tokens, the data of its plugins and the flows of its pages.

use std::sync::Arc;

use anyhow::{Context, Result, bail};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::value::{Map, Value};

use crate::session::Session;
use crate::watch::Watch;

/// Writes a value down some keys, and makes the maps that are not there: `assoc-in`.
pub fn write_in(value: &mut Value, path: &[Value], leaf: Value) {
    let Some((first, rest)) = path.split_first() else {
        *value = leaf;
        return;
    };
    let mut map = match std::mem::take(value) {
        Value::Map(map) => map,
        _ => Arc::new(Map::default()),
    };
    let mut inside = map.find(first).cloned().unwrap_or_default();
    write_in(&mut inside, rest, leaf);
    Arc::make_mut(&mut map).insert(first.clone(), inside);
    *value = Value::Map(map);
}

/// Takes a key away, and leaves the map where it was: `dissoc` inside of `update-in-when`.
pub fn take_from(value: &mut Value, path: &[Value]) {
    let (Some((first, rest)), Value::Map(map)) = (path.split_first(), value) else {
        return;
    };
    let Some(mut inside) = map.find(first).cloned() else { return };
    let map = Arc::make_mut(map);
    if rest.is_empty() {
        map.remove(first);
    } else {
        take_from(&mut inside, rest);
        map.insert(first.clone(), inside);
    }
}

impl<W: Watch> Session<'_, W> {
    /// Changes the `:data` of the file. Its layers are not the ones of now.
    pub(crate) fn change_data(&mut self, change: impl FnOnce(&mut Value) -> Result<()>) -> Result<()> {
        let file = self.open.files.get_mut(&self.open.id).context("the file is not there")?;
        let Value::Map(all) = &mut Arc::make_mut(file).value else {
            bail!("the file is not a map");
        };
        let mut data = all.get(kw::DATA).clone();
        let changed = change(&mut data);
        Arc::make_mut(all).set(kw::DATA, data);
        changed
    }

    /// `:set-flow`
    pub(crate) fn add_flow(&mut self, id: Uuid, name: &str, board: Uuid) -> Result<()> {
        let page = self.open.pages[self.open.page].id;
        let flow = Value::map([
            (kw::ID, id.into()),
            (kw::NAME, name.into()),
            (Keyword::new("starting-frame"), board.into()),
        ]);
        let path = [kw::PAGES_INDEX.into(), page.into(), Keyword::new("flows").into(), id.into()];
        self.change_data(|data| {
            write_in(data, &path, flow);
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_down_some_keys_goes_away_and_leaves_its_map() {
        let mut value = Value::Nil;
        let path: Vec<Value> = vec![Keyword::new("plugin-data").into(), Keyword::new("shared/sample").into(), "key".into()];
        write_in(&mut value, &path, "Hello".into());
        let space = |value: &Value| value.get(Keyword::new("plugin-data")).get(Keyword::new("shared/sample"));
        assert_eq!(space(&value).as_map().unwrap().get("key").as_text(), Some("Hello"));
        take_from(&mut value, &path);
        assert!(space(&value).as_map().unwrap().is_empty());
        take_from(&mut value, &["other".into(), "key".into()]);
        assert_eq!(value.as_map().unwrap().len(), 1);
    }
}
