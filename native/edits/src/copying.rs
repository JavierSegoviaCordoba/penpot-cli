// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A new copy of a component of the file or of one of its libraries: the operation `copy`, with `instantiate-component` of the page.

use anyhow::{Context, Result, bail};
use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::component::component_of;
use penpot_sync_engine::model::File;
use penpot_sync_engine::sync::new_copy;
use penpot_sync_engine::value::Value;
use serde_json::{Map, Value as Json};

use crate::asked::New;
use crate::operation::Copy;
use crate::properties::{key, properties};
use crate::session::Session;
use crate::watch::Watch;
use crate::writing::plain;

const MOST_SAID: usize = 12;

/// `near` of the program: names are the same without looking at the capitals, nor at the spaces around a slash.
fn near(name: &str) -> String {
    let lower = name.to_lowercase();
    lower.split('/').map(str::trim).collect::<Vec<_>>().join("/")
}

/// The path and the name of a component.
fn full(component: &Value) -> String {
    let text = |key| component.get(key).as_text().unwrap_or_default().to_owned();
    match (text(key("path")), text(kw::NAME)) {
        (path, name) if path.is_empty() => name,
        (path, name) => format!("{path} / {name}"),
    }
}

fn has_props(component: &Value, props: &Map<String, Json>) -> bool {
    let own = properties(component);
    props.iter().all(|(name, value)| {
        let found = own.iter().rev().find(|(known, _)| known.to_lowercase() == name.to_lowercase());
        found.is_some_and(|(_, known)| *known == plain(value))
    })
}

impl<W: Watch> Session<'_, W> {
    /// `find-component`: the library and the component.
    pub(crate) fn find_component(&self, asked: &Copy) -> Result<(Uuid, Uuid)> {
        self.find_in(asked, false)
    }

    /// A component of the file.
    pub(crate) fn own_component(&self, name: &str) -> Result<Uuid> {
        let asked = Copy {
            component: name.to_owned(),
            library: None,
            props: Map::new(),
        };
        Ok(self.find_in(&asked, true)?.1)
    }

    /// `ctx.componentOf` of the program: the one of a main, of a copy, or the first one of a board with variants.
    pub(crate) fn component_or_its_layer(&mut self, component: Option<&str>, layer: Option<&str>) -> Result<Uuid> {
        if let Some(component) = component {
            return self.own_component(component);
        }
        let id = self.layer(layer.context("say the component")?)?;
        let layer = self.open.now().get(id).context("the layer is not there")?;
        if let Some(component) = component_of(layer) {
            self.component(component)?;
            return Ok(component);
        }
        let first = self.variants(id)?.first().and_then(|component| component.get(kw::ID).as_uuid());
        first.context("the layer is not a component")
    }

    fn find_in(&self, asked: &Copy, own: bool) -> Result<(Uuid, Uuid)> {
        let name = match self.names.get(&asked.component) {
            Some(id) => id.to_string(),
            None => asked.component.clone(),
        };
        let called = |file: &File| file.value.get(kw::NAME).as_text().unwrap_or_default().to_owned();
        let wanted = |file: &File| match &asked.library {
            Some(library) => called(file) == *library || file.id.to_string() == *library,
            None => true,
        };
        let files: Vec<_> = self
            .open
            .files
            .values()
            .filter(|file| wanted(file) && (!own || file.id == self.open.id))
            .collect();
        if files.is_empty() {
            bail!("no library {}", asked.library.as_deref().unwrap_or_default());
        }
        let mut found = Vec::new();
        for file in files {
            let all = file.data(kw::COMPONENTS);
            for (_, component) in all.as_map().into_iter().flat_map(|all| all.iter()) {
                let id = component.get(kw::ID).as_uuid().context("a component has no id")?;
                let named = id.to_string() == name || near(&name) == near(&full(component));
                if named && !component.get(kw::DELETED).truthy() && has_props(component, &asked.props) {
                    found.push((file.id, id, format!("{} {}", called(file), values(component))));
                }
            }
        }
        match found.as_slice() {
            [(file, id, _)] => Ok((*file, *id)),
            [] => bail!("no component {}{}", asked.component, with_props(&asked.props)),
            all => {
                let said: Vec<&str> = all.iter().take(MOST_SAID).map(|(_, _, said)| said.as_str()).collect();
                bail!(
                    "{} components are called {}: add props, library or use its id. {}",
                    all.len(),
                    asked.component,
                    said.join("; ")
                )
            }
        }
    }

    pub(crate) fn copy(&mut self, new: &New<Copy>) -> Result<()> {
        self.open_place(&new.place)?;
        let (library, component) = self.find_component(&new.own)?;
        let id = self.instance(library, component)?;
        self.settle()?;
        self.place(id, &new.place, &new.set)
    }

    /// `instantiate-component`, in the corner of the page that is open.
    pub(crate) fn instance(&mut self, library: Uuid, component: Uuid) -> Result<Uuid> {
        self.put_layers();
        let layers = new_copy(&self.open.files[&library], component)?;
        let id = layers.first().context("the component has no layers")?.id();
        self.add(layers, true)?;
        self.write_tokens_of(&[id])?;
        self.lay_out_later(None, vec![id]);
        Ok(id)
    }
}

fn values(component: &Value) -> String {
    let all = properties(component).into_iter().map(|(name, value)| format!("{name}={value}"));
    all.collect::<Vec<_>>().join(", ")
}

fn with_props(props: &Map<String, Json>) -> String {
    if props.is_empty() {
        return String::new();
    }
    format!(" with {}", Json::Object(props.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_the_same_with_other_spaces() {
        assert_eq!(near("Cards /Small"), near("cards / small"));
        assert_ne!(near("Cards / Small"), near("Cards / Large"));
    }
}
