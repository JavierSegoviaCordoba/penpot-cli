// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.
//! The properties of the variants of a component: the operation `property`, with `app.common.logic.variant-properties`.

use anyhow::{Context, Result, bail, ensure};
use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::value::Value;
use serde::Deserialize;
use serde_json::{Map, Value as Json};

use crate::batch::Batch;
use crate::properties::{key, name_of, prepared, properties, unique, with_name, with_new, with_value};
use crate::session::Session;
use crate::watch::Watch;
use crate::writing::plain;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Property {
    /// A layer of the component, or the board of its variants.
    pub id: Option<String>,
    pub component: Option<String>,
    /// Another property, with the name that Penpot gives or with this one.
    pub add: Option<Json>,
    /// Its name or its place.
    pub remove: Option<Json>,
    /// Its name or its place, and the new name.
    pub rename: Option<(Json, String)>,
    /// The value that each property has in this variant.
    pub value: Option<Map<String, Json>>,
}

/// What a new property says in each variant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fill {
    /// `Value 1` in the first one, `Value 2` in the next one.
    Numbered,
    Nothing,
    /// The same in all of them.
    One,
}

fn place(all: &[(String, String)], said: &Json) -> Result<usize> {
    let at = match said.as_u64() {
        Some(at) => usize::try_from(at).ok(),
        None => {
            let name = plain(said).to_lowercase();
            all.iter().position(|(known, _)| known.to_lowercase() == name)
        }
    };
    at.filter(|at| *at < all.len()).with_context(|| format!("no property {}", plain(said)))
}

fn main_of(component: &Value) -> Result<Uuid> {
    component.get(kw::MAIN_INSTANCE_ID).as_uuid().context("the component has no main")
}

/// `generate-add-new-property`. `variants`: in the order of a person.
pub fn add_property(batch: &mut Batch, variants: &[Value], fill: Fill) -> Result<()> {
    let name = variants.last().map(new_name).context("the board has no variants")?;
    for (number, component) in variants.iter().enumerate() {
        let value = match fill {
            Fill::Numbered => format!("Value {}", number + 1),
            Fill::Nothing => String::new(),
            Fill::One => "Value 1".to_owned(),
        };
        batch.component(with_new(component, &name, &value));
        if value.is_empty() {
            continue;
        }
        batch.layers(&[main_of(component)?], |main| {
            let old = main.get(key("variant-name")).as_text().unwrap_or_default().to_owned();
            let name = if old.is_empty() { value.clone() } else { format!("{old}, {value}") };
            main.set(key("variant-name"), name.as_str());
        })?;
    }
    Ok(())
}

/// The name that Penpot gives to one more property of a component.
pub fn new_name(component: &Value) -> String {
    let names: Vec<String> = properties(component).into_iter().map(|(name, _)| name).collect();
    unique(&names, &format!("Property {}", next_number(&names)))
}

/// `next-property-number`
fn next_number(names: &[String]) -> usize {
    let number = |name: &String| {
        let after = name.split("Property ").skip(1);
        let digits = |rest: &str| -> String { rest.chars().take_while(char::is_ascii_digit).collect() };
        after.map(digits).find_map(|digits| digits.parse::<usize>().ok())
    };
    let most = names.iter().filter_map(number).max().unwrap_or_default();
    most.max(names.len()) + 1
}

impl<W: Watch> Session<'_, W> {
    pub(crate) fn property(&mut self, asked: &Property) -> Result<()> {
        let id = self.component_or_its_layer(asked.component.as_deref(), asked.id.as_deref())?;
        let component = self.component(id)?;
        let board = Self::board_of_variants(&component).context("no variants there")?;
        self.layer(&main_of(&component)?.to_string())?;
        let own = properties(&component);
        if let Some(add) = asked.add.as_ref().filter(|add| ![Json::Null, Json::Bool(false)].contains(add)) {
            let mut batch = self.batch();
            add_property(&mut batch, &self.variants(board)?, Fill::One)?;
            self.commit_batch(batch)?;
            self.settle()?;
            let last = own.len();
            return match add.as_str() {
                Some(name) => self.rename_property(board, last, name),
                None => Ok(()),
            };
        }
        if let Some(which) = &asked.remove {
            return self.remove_property(board, place(&own, which)?);
        }
        if let Some((which, name)) = &asked.rename {
            return self.rename_property(board, place(&own, which)?, name);
        }
        let Some(values) = &asked.value else {
            bail!("property: add, remove, rename or value");
        };
        for (name, value) in values {
            self.write_property(id, place(&own, &Json::String(name.clone()))?, &plain(value))?;
            self.settle()?;
        }
        Ok(())
    }

    /// `update-property-name`
    fn rename_property(&mut self, board: Uuid, at: usize, name: &str) -> Result<()> {
        let name = prepared(name)?;
        ensure!(!name.is_empty(), "a property has a name");
        let variants = self.variants(board)?;
        let mut names: Vec<String> = variants
            .last()
            .map(properties)
            .unwrap_or_default()
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        if names.get(at) == Some(&name) {
            return Ok(());
        }
        ensure!(at < names.len(), "no property {at}");
        names.remove(at);
        let name = unique(&names, &name);
        let mut batch = self.batch();
        for component in &variants {
            batch.component(with_name(component, at, &name));
        }
        self.commit_batch(batch)
    }

    /// `generate-update-property-value`, in a commit of its own.
    pub(crate) fn write_property(&mut self, id: Uuid, at: usize, value: &str) -> Result<()> {
        let component = with_value(&self.component(id)?, at, &prepared(value)?);
        let name = name_of(&component);
        let mut batch = self.batch();
        batch.layers(&[main_of(&component)?], |main| main.set(key("variant-name"), name.as_str()))?;
        batch.component(component);
        self.commit_batch(batch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_property_counts_the_ones_that_there_are() {
        let names = |all: &[&str]| all.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
        assert_eq!(next_number(&[]), 1);
        assert_eq!(next_number(&names(&["state"])), 2);
        assert_eq!(next_number(&names(&["Property 7", "state"])), 8);
    }

    #[test]
    fn a_property_goes_by_its_name_or_its_place() {
        let all = [("State".to_owned(), "open".to_owned())];
        assert_eq!(place(&all, &Json::from("state")).unwrap(), 0);
        assert_eq!(place(&all, &Json::from(0)).unwrap(), 0);
        assert!(place(&all, &Json::from(1)).is_err());
    }
}
