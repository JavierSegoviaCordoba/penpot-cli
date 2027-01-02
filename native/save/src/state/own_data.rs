// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What is of the file itself: its tokens, and what plugins keep in any place of it. `app.common.files.tokens`.

use std::sync::Arc;

use anyhow::{Context, Result, bail};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::value::{Map, Value};

use super::State;
use super::library::change_in;

pub const TOKENS_STATUS: &str = "penpot/tokens-status";

fn key(name: &str) -> Keyword {
    Keyword::new(name)
}

/// `make-tokens-status`.
fn status(change: &Value) -> Value {
    let ids = |name| match change.get(key(name)) {
        Value::Nil => Value::set(Vec::new()),
        ids => ids,
    };
    let active = Value::map([(key("active-theme-ids"), ids("theme-ids")), (key("active-set-ids"), ids("set-ids"))]);
    Value::Tagged(Arc::new((TOKENS_STATUS.into(), active)))
}

/// Sets, or takes away with a nil, what a plugin keeps with a name.
fn set_plugin_data(place: &mut Map, namespace: &Value, name: &Value, value: &Value) {
    let there = place.get(kw::PLUGIN_DATA).as_map().is_some_and(|spaces| spaces.find(namespace).is_some());
    if value.is_nil() && !there {
        return;
    }
    change_in(place, kw::PLUGIN_DATA, |spaces| {
        change_in(spaces, namespace.clone(), |names| match value {
            Value::Nil => names.remove(name),
            value => names.insert(name.clone(), value.clone()),
        });
    });
}

impl State {
    fn set_or_remove(&mut self, key: Keyword, value: Value) {
        match value {
            Value::Nil => self.data.remove(&key.into()),
            value => self.data.set(key, value),
        }
    }

    pub(super) fn set_tokens_lib(&mut self, change: &Value) {
        self.data.set(key("tokens-lib"), change.get(key("tokens-lib")));
    }

    /// The file itself is the same as none.
    pub(super) fn set_tokens_source(&mut self, change: &Value) -> Result<()> {
        let source = change.get(key("library-id"));
        let own = source.as_uuid() == Some(self.id()?);
        self.set_or_remove(key("tokens-source"), if own { Value::Nil } else { source });
        Ok(())
    }

    pub(super) fn set_tokens_status(&mut self, change: &Value) -> Result<()> {
        let is_away = self.data(key("tokens-source")).as_uuid().is_some();
        if self.data(key("tokens-lib")).is_nil() && !is_away {
            bail!("the themes of a file without tokens change, and the save does not know how to make it");
        }
        self.data.set(key("tokens-status"), status(change));
        Ok(())
    }

    pub(super) fn set_own_tokens_status(&mut self, change: &Value) {
        let said = ["theme-ids", "set-ids"].iter().any(|name| !change.get(key(name)).is_nil());
        self.set_or_remove(key("own-tokens-status"), if said { status(change) } else { Value::Nil });
    }

    pub(super) fn set_plugin_data(&mut self, change: &Value) -> Result<()> {
        let id = |name| change.get(key(name)).as_uuid().context("the data of a plugin does not say its place");
        let (namespace, name, value) = (change.get(key("namespace")), change.get(kw::KEY), change.get(key("value")));
        let set = |place: &mut Map| set_plugin_data(place, &namespace, &name, &value);
        let kind = change.get(key("object-type")).as_keyword().map_or("nothing", Keyword::name);
        match kind {
            "file" => set(&mut self.data),
            "page" => {
                if let Some(page) = self.page_mut(id("object-id")?) {
                    set(&mut page.own);
                }
            }
            "shape" => self.set_data_of_layer(id("page-id")?, id("object-id")?, set),
            "color" => self.set_entry(kw::COLORS, id("object-id")?, set),
            "typography" => self.set_entry(kw::TYPOGRAPHIES, id("object-id")?, set),
            "component" => self.set_entry(kw::COMPONENTS, id("object-id")?, set),
            other => bail!("a plugin keeps data in {other}, that the save does not know"),
        }
        Ok(())
    }

    fn set_data_of_layer(&mut self, page: Uuid, layer: Uuid, set: impl FnOnce(&mut Map)) {
        let Some(page) = self.page_mut(page) else { return };
        page.layers.update(layer, |layer| {
            let mut place = Map::default();
            place.set(kw::PLUGIN_DATA, layer.get(kw::PLUGIN_DATA));
            set(&mut place);
            match place.get(kw::PLUGIN_DATA) {
                Value::Nil => {}
                data => layer.set(kw::PLUGIN_DATA, data.clone()),
            }
        });
    }
}
