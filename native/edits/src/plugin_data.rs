// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What the plugins keep in a file, in its pages, its components and its layers: the operation `plugin-data`, with `set-plugin-data` of the page.

use anyhow::{Context, Result, bail, ensure};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::value::{Shape, Value};
use serde::{Deserialize, Deserializer};

use crate::commit::By;
use crate::data::{take_from, write_in};
use crate::properties::key;
use crate::session::Session;
use crate::updating::Touches;
use crate::watch::Watch;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginData {
    pub id: Option<String>,
    pub page: Option<String>,
    pub component: Option<String>,
    /// What every plugin reads.
    pub namespace: Option<String>,
    /// What only one of them does.
    pub plugin: Option<String>,
    pub key: String,
    /// Nothing takes it away.
    pub value: Option<String>,
    /// The value that was read before, when somebody says it. An empty one is the same as none.
    #[serde(default, deserialize_with = "said")]
    pub was: Option<Option<String>>,
}

fn said<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Option<String>>, D::Error> {
    Option::deserialize(from).map(Some)
}

impl PluginData {
    fn space(&self) -> Result<Keyword> {
        match (&self.namespace, &self.plugin) {
            (Some(name), _) => Ok(Keyword::new(&format!("shared/{name}"))),
            (None, Some(name)) => Ok(Keyword::new(&format!("plugin/{name}"))),
            (None, None) => bail!("namespace is missing"),
        }
    }

    fn check(&self, saved: &Value) -> Result<()> {
        let space = saved.get(key("plugin-data")).get(self.space()?);
        let now = space
            .as_map()
            .and_then(|space| space.get(self.key.as_str()).as_text())
            .unwrap_or_default();
        let was = self.was.as_ref().map(|was| was.as_deref().unwrap_or_default());
        ensure!(
            was.is_none_or(|was| was == now),
            "`{}` has another value than the one that was read: something changed it, so read it again",
            self.key
        );
        Ok(())
    }

    fn write(&self, place: &mut Value, before: &[Value]) -> Result<()> {
        let mut path = before.to_vec();
        path.extend([key("plugin-data").into(), self.space()?.into(), self.key.as_str().into()]);
        match &self.value {
            Some(value) => write_in(place, &path, value.as_str().into()),
            None => take_from(place, &path),
        }
        Ok(())
    }
}

impl<W: Watch> Session<'_, W> {
    pub(crate) fn plugin_data(&mut self, asked: &PluginData) -> Result<()> {
        ensure!(!asked.key.is_empty(), "key is missing");
        if let Some(id) = &asked.id {
            let id = self.layer(id)?;
            return self.plugin_data_of(id, asked);
        }
        let data = self.open.file().value.get(kw::DATA);
        let (place, saved): (Vec<Value>, Value) = if let Some(page) = &asked.page {
            let page = self.page_id(page)?;
            (vec![kw::PAGES_INDEX.into(), page.into()], self.in_page(page))
        } else if let Some(component) = &asked.component {
            let component = self.own_component(component)?;
            (vec![kw::COMPONENTS.into(), component.into()], self.component(component)?)
        } else {
            (Vec::new(), data)
        };
        asked.check(&saved)?;
        self.change_data(|data| asked.write(data, &place))
    }

    fn plugin_data_of(&mut self, id: Uuid, asked: &PluginData) -> Result<()> {
        let name = key("plugin-data");
        let holder = |layer: &Shape| Value::map([(name, layer.get(name))]);
        let layer = self.open.now().get(id).context("the layer is not there")?;
        let mut kept = holder(layer);
        asked.check(&kept)?;
        asked.write(&mut kept, &[])?;
        let (page, group, heard) = (self.open.page, self.history.new_group(), self.heard.len());
        self.commit(By::Edit, group, |session| {
            let objects = &mut session.open.pages[page].objects;
            let mut layer = objects.get(id).context("the layer is not there")?.as_ref().clone();
            layer.set(name, kept.get(name));
            objects.set(id, layer);
            Ok(())
        })?;
        // The components do not follow it: `components-changed` only looks at the changes of layers.
        self.heard.truncate(heard);
        let space = asked.space()?;
        let empty = kept.get(name).get(space).as_map().is_none_or(|space| space.is_empty());
        if asked.value.is_some() || !empty {
            return Ok(());
        }
        self.update_as(Touches::No, &[id], &[], |layer, _| {
            let mut kept = layer.get(name).as_map().cloned().unwrap_or_default();
            kept.remove(&space.into());
            if kept.is_empty() {
                layer.remove(name);
            } else {
                layer.set(name, Value::Map(kept.into()));
            }
            Ok(())
        })
    }
}
