// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The changes of components: `app.common.types.components-list` and `app.common.types.file`.

use std::sync::Arc;

use anyhow::{Context, Result};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::model::tree::with_children_ids;
use penpot_sync_engine::value::{Map, Value};

use super::apply::id_of;
use super::library::change_in;
use super::{State, plain_layers};

/// What a change only writes when it says it.
const KEPT: [&str; 4] = ["name", "path", "main-instance-id", "main-instance-page"];
/// What goes away when a change does not say it.
const SAID: [&str; 4] = ["objects", "annotation", "variant-id", "variant-properties"];

fn key(name: &str) -> Keyword {
    Keyword::new(name)
}

/// The layers of the deleted components as plain maps.
pub(super) fn make_plain(data: &mut Map) {
    let tagged = |component: &Value| matches!(component.get(kw::OBJECTS), Value::Tagged(_));
    let Some(components) = data.get(kw::COMPONENTS).as_map() else { return };
    let odd: Vec<Value> = components
        .iter()
        .filter(|(_, component)| tagged(component))
        .map(|(id, _)| id.clone())
        .collect();
    if odd.is_empty() {
        return;
    }
    change_in(data, kw::COMPONENTS, |components| {
        for id in odd {
            change_in(components, id, |component| {
                component.set(kw::OBJECTS, plain_layers(component.get(kw::OBJECTS)))
            });
        }
    });
}

impl State {
    pub(super) fn add_component(&mut self, change: &Value, now: i64) -> Result<()> {
        let id = id_of(change)?;
        let mut component = Map::default();
        component.set(kw::ID, id);
        KEPT.iter().for_each(|name| component.set(key(name), change.get(key(name))));
        component.set(kw::MODIFIED_AT, Value::Date(now));
        for name in &SAID[1..] {
            let value = change.get(key(name));
            if value.truthy() {
                component.set(key(name), value);
            }
        }
        change_in(&mut self.data, kw::COMPONENTS, |components| {
            components.insert(id.into(), Value::Map(Arc::new(component)))
        });
        Ok(())
    }

    pub(super) fn change_component(&mut self, change: &Value, now: i64) -> Result<()> {
        let said = |name: &&str| (key(name), change.get(key(name)));
        let date = change.get(kw::MODIFIED_AT);
        self.set_entry(kw::COMPONENTS, id_of(change)?, |component| {
            for (key, value) in KEPT.iter().map(said).filter(|(_, value)| !value.is_nil()) {
                component.set(key, value);
            }
            for (key, value) in SAID.iter().map(said) {
                match value {
                    Value::Nil => component.remove(&key.into()),
                    value => component.set(key, plain_layers(&value)),
                }
            }
            component.set(kw::MODIFIED_AT, if date.is_nil() { Value::Date(now) } else { date });
        });
        Ok(())
    }

    /// It is kept with its layers, to come back.
    pub(super) fn delete_component(&mut self, change: &Value, now: i64) -> Result<()> {
        let id = id_of(change)?;
        if change.get(key("skip-undelete?")).truthy() {
            self.take_away(kw::COMPONENTS, id);
            return Ok(());
        }
        anyhow::ensure!(
            change.get(key("delta")).is_nil(),
            "a component is deleted with its layers in another place, and the save does not know how to do it"
        );
        let component = self.entry(kw::COMPONENTS, id);
        let layers = match component.get(kw::OBJECTS) {
            Value::Nil => self.layers_of_main(component),
            layers => layers,
        };
        self.set_entry(kw::COMPONENTS, id, |component| {
            component.set(kw::OBJECTS, layers);
            component.set(kw::MODIFIED_AT, Value::Date(now));
            component.set(kw::DELETED, true);
        });
        Ok(())
    }

    fn layers_of_main(&self, component: &Value) -> Value {
        let found = || {
            let page = self.page(component.get(kw::MAIN_INSTANCE_PAGE).as_uuid()?)?;
            let ids = with_children_ids(&page.layers, component.get(kw::MAIN_INSTANCE_ID).as_uuid()?);
            let layer = |id: Uuid| Some((Value::from(id), Value::Shape(page.layers.get(id)?.clone())));
            Some(ids.into_iter().filter_map(layer).collect::<Map>())
        };
        Value::Map(Arc::new(found().unwrap_or_default()))
    }

    pub(super) fn restore_component(&mut self, change: &Value, now: i64) -> Result<()> {
        let id = id_of(change)?;
        let component = self.entry(kw::COMPONENTS, id);
        let page = change.get(kw::PAGE_ID);
        let of_main = if page.is_nil() {
            component.get(kw::MAIN_INSTANCE_PAGE)
        } else {
            page.clone()
        };
        let variant = if component.get(key("variant-id")).is_nil() {
            None
        } else {
            let page = self.page(of_main.as_uuid().context("a component has no page")?);
            let main = component.get(kw::MAIN_INSTANCE_ID).as_uuid();
            let main = page.zip(main).and_then(|(page, main)| page.layers.get(main));
            Some(main.map_or(Value::Nil, |main| main.get(key("variant-id"))))
        };
        self.set_entry(kw::COMPONENTS, id, |component| {
            component.remove(&kw::OBJECTS.into());
            component.remove(&kw::DELETED.into());
            component.set(kw::MODIFIED_AT, Value::Date(now));
            if !page.is_nil() {
                component.set(kw::MAIN_INSTANCE_PAGE, page);
            }
            if let Some(variant) = variant {
                component.set(key("variant-id"), variant);
            }
        });
        Ok(())
    }
}
