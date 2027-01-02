// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A property that the variants do not have any more: `generate-remove-property`, with `sanitize-properties-set`.

use anyhow::{Context, Result, bail, ensure};
use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::value::Value;

use crate::properties::{base_and_number, key, name_of, properties, with, with_value};
use crate::session::Session;
use crate::watch::Watch;

/// `property-max-length`
const LONGEST: usize = 60;

/// `unique-property-text`
fn unique_text(taken: &[String], text: &str) -> Result<String> {
    if !taken.iter().any(|known| known == text) {
        return Ok(text.to_owned());
    }
    let (base, number) = base_and_number(text);
    let mut names = (number.max(1)..).map(|number| format!("{base} ({number})"));
    let name = names.find(|name| !taken.contains(name)).context("there is no number left")?;
    ensure!(
        !base.is_empty() && name.chars().count() <= LONGEST,
        "two variants that are left with the same values, and no room for a number, are not done yet"
    );
    Ok(name)
}

/// The variants without one of their properties. The first ones keep their values.
fn without(variants: &[Value], at: usize) -> Result<Vec<Value>> {
    let list = key("variant-properties");
    let mut done: Vec<Value> = Vec::new();
    for component in variants {
        let mut all = component.get(list).items().unwrap_or_default().to_vec();
        ensure!(at < all.len(), "a variant does not have the property {at}");
        all.remove(at);
        let mut new = with(component, &[(list, Value::vector(all))]);
        let own = properties(&new);
        let names = |all: &[(String, String)]| all.iter().map(|(name, _)| name.clone()).collect::<Vec<_>>();
        if done.first().is_some_and(|first| names(&properties(first)) != names(&own)) {
            bail!("variants that do not have the same properties are not done yet");
        }
        if done.iter().any(|known| properties(known) == own) {
            let last = own.iter().rposition(|(_, value)| !value.trim().is_empty()).unwrap_or_default();
            let taken: Vec<String> = done.iter().map(|known| properties(known)[last].1.clone()).collect();
            new = with_value(&new, last, &unique_text(&taken, &own[last].1)?);
        }
        done.push(new);
    }
    Ok(done)
}

impl<W: Watch> Session<'_, W> {
    /// `remove-property`
    pub(crate) fn remove_property(&mut self, board: Uuid, at: usize) -> Result<()> {
        let variants = self.variants(board)?;
        let count = variants.first().map(|component| properties(component).len()).unwrap_or_default();
        ensure!(count > 1, "a variant keeps at least one property");
        let mut batch = self.batch();
        for component in without(&variants, at)? {
            let main = component.get(kw::MAIN_INSTANCE_ID).as_uuid().context("the component has no main")?;
            let name = name_of(&component);
            batch.layers(&[main], |main| main.set(key("variant-name"), name.as_str()))?;
            batch.component(component);
        }
        self.commit_batch(batch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_variants_that_are_left_equal_get_a_number() {
        let variant = |size: &str, state: &str| {
            let one = |name: &str, value: &str| Value::map([(key("name"), name.into()), (key("value"), value.into())]);
            Value::map([(key("variant-properties"), Value::vector(vec![one("size", size), one("state", state)]))])
        };
        let all = [variant("small", "open"), variant("large", "open"), variant("large", "closed")];
        let values = |at| -> Vec<String> { without(&all, at).unwrap().iter().map(name_of).collect() };
        assert_eq!(values(0), ["open", "open (1)", "closed"]);
        assert_eq!(values(1), ["small", "large", "large (1)"]);
    }
}
