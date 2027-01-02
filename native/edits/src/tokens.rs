// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A token with another value, in its library and in every layer that has it.

use anyhow::{Context, Result};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::value::{Map, Value};
use penpot_tokens::library::set_token;
use penpot_tokens::write::{Active, Written, write_in};
use penpot_update::open::Leaf;
use std::rc::Rc;
use std::sync::Arc;

use crate::commit::By;
use crate::session::Session;
use crate::watch::Watch;

impl<W: Watch> Session<'_, W> {
    /// `update-token`, and then `propagate-workspace-tokens`.
    pub(crate) fn token(&mut self, set: &str, name: &str, value: &str) -> Result<()> {
        let file = self.open.files.get_mut(&self.open.id).context("the file is not there")?;
        let Value::Map(all) = &mut Arc::make_mut(file).value else {
            anyhow::bail!("the file is not a map");
        };
        let Value::Map(mut inside) = all.get(kw::DATA).clone() else {
            anyhow::bail!("the file has no data");
        };
        let mut library = inside.get(Keyword::new("tokens-lib")).clone();
        let change = change(&library, set, name, value)?;
        set_token(&mut library, &change)?;
        self.active = None;
        Arc::make_mut(&mut inside).set(Keyword::new("tokens-lib"), library);
        Arc::make_mut(all).set(kw::DATA, Value::Map(inside));
        self.write_tokens()
    }

    /// `propagate-workspace-tokens`.
    pub(crate) fn write_tokens(&mut self) -> Result<()> {
        let group = self.history.new_group();
        let mut asked = None;
        self.commit(By::Tokens, group, |session| {
            asked = Some(session.open.write_tokens(session.fonts)?);
            Ok(())
        })?;
        let asked = asked.context("the tokens were not written")?;
        self.lay_out_later(None, asked.boards);
        self.measure_later(&asked.texts, None, false);
        Ok(())
    }
}

impl<W: Watch> Session<'_, W> {
    /// `propagate-workspace-tokens` with a scope: only in some layers of the open page, and in what they have inside.
    pub(crate) fn write_tokens_of(&mut self, roots: &[Uuid]) -> Result<()> {
        let Some(active) = self.active()? else { return Ok(()) };
        let group = self.history.new_group();
        let page = self.open.page;
        let mut asked = None;
        self.commit(By::Tokens, group, |session| {
            asked = Some(session.put_values(page, |current, objects| write_in(&active, roots, current, objects))?);
            Ok(())
        })?;
        let asked = asked.context("the tokens were not written")?;
        self.lay_out_later(None, asked.boards);
        self.measure_later(&asked.texts, None, false);
        Ok(())
    }

    /// The values of the tokens, read once until one of them is another one. Its guides and its backgrounds can be old ones.
    pub(crate) fn active(&mut self) -> Result<Option<Rc<Active>>> {
        if self.active.is_none() {
            let active = Active::of(&self.open.files, self.open.id, self.fonts)?;
            self.active = Some(active.map(Rc::new));
        }
        Ok(self.active.clone().flatten())
    }

    /// Writes values of tokens in the layers of the open page.
    pub(crate) fn put_values(
        &mut self,
        page: usize,
        write: impl FnOnce(&Objects, &mut Objects) -> penpot_sync_engine::refused::Result<Written>,
    ) -> Result<Written> {
        let Leaf { objects, guides, .. } = &mut self.open.pages[page];
        let current = objects.clone();
        let written = write(&current, objects)?;
        for id in &written.changed {
            if let (Some(before), Some(after)) = (current.get(*id), objects.get(*id)) {
                guides.follow(before, after);
            }
        }
        let is_text = |id: &Uuid| objects.get(*id).is_some_and(|layer| layer.kind() == Some(kw::TEXT));
        self.open.texts.extend(written.changed.iter().copied().filter(is_text));
        self.open.bring_fonts()?;
        self.open.stage.update(&self.open.pages[page].objects)?;
        Ok(written)
    }
}

/// The change `:set-token` that gives a token another value.
fn change(library: &Value, set: &str, name: &str, value: &str) -> Result<Value> {
    let set = find(library, "penpot/token-set", set).with_context(|| format!("no set of tokens {set}"))?;
    let token = find(&set, "penpot/token", name).with_context(|| format!("no token {name}"))?;
    let mut attributes: Map = token.as_map().cloned().unwrap_or_default();
    attributes.set(Keyword::new("value"), value);
    Ok(Value::map([
        (Keyword::new("set-id"), set.get(kw::ID)),
        (Keyword::new("token-id"), token.get(kw::ID)),
        (Keyword::new("attrs"), Value::Map(attributes.into())),
    ]))
}

/// What is inside of the first record of that kind with that name.
fn find(value: &Value, tag: &str, name: &str) -> Option<Value> {
    match value {
        Value::Tagged(tagged) if &*tagged.0 == tag => (tagged.1.get(kw::NAME).as_text() == Some(name)).then(|| tagged.1.clone()),
        Value::Tagged(tagged) => find(&tagged.1, tag, name),
        Value::Map(map) => map.iter().find_map(|(_, inside)| find(inside, tag, name)),
        other => other.items()?.iter().find_map(|inside| find(inside, tag, name)),
    }
}
