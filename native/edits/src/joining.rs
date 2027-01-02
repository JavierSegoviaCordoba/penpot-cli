// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A component that goes into the board of some variants, and is one of them from then on: `generate-make-shapes-variant` of Penpot.

use anyhow::{Context, Result, bail, ensure};
use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::component::{component_of, is_main};
use penpot_sync_engine::value::{Shape, Value};

use crate::batch::Batch;
use crate::naming::{named, parts};
use crate::properties::{clipped, key, name_of, properties, with, with_new, with_value};
use crate::property::{Fill, add_property, new_name};
use crate::session::Session;
use crate::watch::Watch;

/// `remove-prefix`
fn without_prefix<'a>(name: &'a str, prefix: &str) -> &'a str {
    let long = format!("{prefix} / ");
    name.strip_prefix(&long).or_else(|| name.strip_prefix(prefix)).unwrap_or(name)
}

/// `path-to-properties`: each part of the path is the value of a property.
fn from_path(component: &Value, first: &[(String, String)], path: &str, least: usize) -> Value {
    let values: Vec<String> = parts(path).into_iter().map(clipped).collect();
    let mut component = with(component, &[(key("variant-properties"), Value::vector(Vec::new()))]);
    for at in 0..values.len().max(least).max(first.len()) {
        let name = match first.get(at) {
            Some((name, _)) => name.clone(),
            None => new_name(&component),
        };
        component = with_new(&component, &name, values.get(at).map_or("", String::as_str));
    }
    component
}

/// `fill-blank-properties`: a variant that says nothing says a number that no other one has.
fn filled(component: Value, used: &[String]) -> Value {
    let own = properties(&component);
    if own.is_empty() || own.iter().any(|(_, value)| !value.trim().is_empty()) {
        return component;
    }
    let mut free = (1..).map(|number| format!("Value {number}")).filter(|value| !used.contains(value));
    match free.next() {
        Some(value) => with_value(&component, own.len() - 1, &value),
        None => component,
    }
}

impl<W: Watch> Session<'_, W> {
    /// What the batch does so that the component of `main` is one more variant of `board`. The layer moves after it.
    pub(crate) fn join_variants(&self, batch: &mut Batch, main: &Shape, board: &Shape) -> Result<()> {
        ensure!(is_main(main), "only a component can go in the board of some variants");
        if main.get(key("variant-id")).truthy() {
            bail!("a variant that goes to the board of other ones is not done yet");
        }
        let component = self.component(component_of(main).context("the main has no component")?)?;
        let variants = self.variants(board.id())?;
        let name = board.get(kw::NAME).as_text().context("the board has no name")?.to_owned();
        // The first layer of the board is the last one that a person sees.
        let first = variants.last().map(properties).unwrap_or_default();
        let own = main.get(kw::NAME).as_text().unwrap_or_default().to_owned();
        let component = from_path(&component, &first, without_prefix(&own, &name), first.len());
        for _ in first.len()..properties(&component).len() {
            let now: Vec<Value> = variants.iter().map(|variant| batch.latest(variant)).collect();
            add_property(batch, &now, Fill::Nothing)?;
        }
        batch.layers(&[main.id()], |main| {
            main.set(key("variant-id"), board.id());
            main.set(kw::NAME, name.as_str());
        })?;
        let used: Vec<String> = variants.iter().flat_map(properties).map(|(_, value)| value).collect();
        let component = filled(component, &used);
        let component = with(&named(&component, &name), &[(key("variant-id"), board.id().into())]);
        let says = name_of(&component);
        batch.component(component);
        batch.layers(&[main.id()], |main| main.set(key("variant-name"), says.as_str()))
    }

    /// `order-variant-children`: the first one is the last layer of the board.
    pub(crate) fn order_variants(&mut self, board: Uuid, mains: &[Uuid]) -> Result<()> {
        let mut batch = self.batch();
        batch.add(penpot_sync_engine::model::Action::Move {
            parent_id: board,
            shapes: mains.iter().rev().copied().collect(),
            index: Some(0),
            ignore_touched: false,
            allow_altering_copies: false,
        })?;
        self.commit_batch(batch)?;
        self.lay_out_later(None, vec![board]);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_name_says_after_the_one_of_the_board_are_values() {
        let first = [("state".to_owned(), "open".to_owned())];
        let component = from_path(&Value::Nil, &first, without_prefix("Cards / idle / small", "Cards"), 1);
        let expected = [("state", "idle"), ("Property 2", "small")].map(|(name, value)| (name.to_owned(), value.to_owned()));
        assert_eq!(properties(&component), expected);
    }

    #[test]
    fn a_variant_that_says_nothing_says_a_new_number() {
        let component = from_path(&Value::Nil, &[], without_prefix("Cards", "Cards"), 1);
        let component = filled(component, &["Value 1".to_owned()]);
        assert_eq!(name_of(&component), "Value 2");
    }
}
