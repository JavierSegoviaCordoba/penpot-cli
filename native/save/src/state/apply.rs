// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `process-changes` of `app.common.files.changes`: the changes of layers are made by the engine, and the rest here.

use anyhow::{Context, Result, bail};
use penpot_sync_engine::apply::apply;
use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::model::{Action, Change, ContainerId, Objects};
use penpot_sync_engine::value::Value;

use super::State;
use super::touched::Touched;

pub(super) fn id_of(change: &Value) -> Result<Uuid> {
    change.get(kw::ID).as_uuid().context("a change does not have its id")
}

impl State {
    /// `now`: the time, in milliseconds, for what is marked with it. When a change is not known, or cannot be made, nothing is of use any more.
    pub fn apply(&mut self, changes: &[Value], now: i64) -> Result<()> {
        let mut touched = Touched::default();
        for change in changes {
            self.change(change, now, &mut touched)?;
        }
        for page in &mut self.pages {
            page.layers.settle();
        }
        self.mark(touched, now);
        Ok(())
    }

    fn change(&mut self, change: &Value, now: i64, touched: &mut Touched) -> Result<()> {
        let kind = change.get(kw::TYPE).as_keyword().context("a change has no type")?;
        match kind.name() {
            "mod-obj" | "add-obj" | "del-obj" | "mov-objects" | "reorder-children" | "reg-objects" => {
                self.change_layers(&Change::from_value(change)?, touched)?;
            }
            "add-page" => self.add_page(change)?,
            "mod-page" => self.change_page(change)?,
            "del-page" => self.delete_page(id_of(change)?),
            "mov-page" => self.move_page(change)?,
            "set-flow" => self.set_in_page(change, "flows", kw::ID)?,
            "set-guide" => self.set_in_page(change, "guides", kw::ID)?,
            "set-default-grid" => self.set_in_page(change, "default-grids", penpot_sync_engine::cljs::Keyword::new("grid-type"))?,
            "set-plugin-data" => self.set_plugin_data(change)?,
            "add-component" => self.add_component(change, now)?,
            "mod-component" => self.change_component(change, now)?,
            "del-component" => self.delete_component(change, now)?,
            "restore-component" => self.restore_component(change, now)?,
            "purge-component" => self.take_away(kw::COMPONENTS, id_of(change)?),
            "add-color" => self.put(kw::COLORS, &change.get(kw::COLOR), now)?,
            "mod-color" => self.replace(kw::COLORS, &change.get(kw::COLOR), now)?,
            "del-color" => self.take_away(kw::COLORS, id_of(change)?),
            "add-typography" => self.put(kw::TYPOGRAPHIES, &change.get(kw::TYPOGRAPHY), now)?,
            "mod-typography" => self.merge(kw::TYPOGRAPHIES, &change.get(kw::TYPOGRAPHY), now)?,
            "del-typography" => self.take_away(kw::TYPOGRAPHIES, id_of(change)?),
            "set-tokens-lib" => self.set_tokens_lib(change),
            "set-tokens-source" => self.set_tokens_source(change)?,
            "set-tokens-status" => self.set_tokens_status(change)?,
            "set-own-tokens-status" => self.set_own_tokens_status(change),
            other => bail!("there is a change of the type {other}, that the save does not know how to make"),
        }
        Ok(())
    }

    fn change_layers(&mut self, change: &Change, touched: &mut Touched) -> Result<()> {
        match change.container {
            // As Penpot, that does nothing for a page that is not there.
            ContainerId::Page(id) => {
                if let Some(page) = self.page_mut(id) {
                    make(&mut page.layers, &change.action, change.container, touched)?;
                }
            }
            ContainerId::Component(id) => {
                let layers = self.entry(kw::COMPONENTS, id).get(kw::OBJECTS);
                if let Value::Map(layers) = layers {
                    let mut layers = Objects::new(layers)?;
                    make(&mut layers, &change.action, change.container, touched)?;
                    layers.settle();
                    self.set_entry(kw::COMPONENTS, id, |component| component.set(kw::OBJECTS, Value::Map(layers.to_map())));
                }
            }
        }
        Ok(())
    }
}

fn make(layers: &mut Objects, action: &Action, container: ContainerId, touched: &mut Touched) -> Result<()> {
    if apply(layers, action)?
        && let Some(layer) = action.layer()
    {
        touched.add(container, layer);
    }
    // The order of a small page is the one in which its layers came.
    if !layers.is_hashed() {
        layers.settle();
    }
    Ok(())
}
