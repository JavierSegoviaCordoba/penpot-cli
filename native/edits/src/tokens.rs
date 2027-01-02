// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A token with another value, in its library and in every layer that has it.

use anyhow::{Context, Result, bail, ensure};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw, next_id};
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::value::{Map, Value};
use penpot_tokens::library::{active_tokens, set_token};
use penpot_tokens::resolve::{Outcome, resolve};
use penpot_tokens::write::{Active, Written, write_in};
use penpot_update::open::Leaf;
use std::rc::Rc;

use crate::commit::By;
use crate::data::write_in as put;
use crate::session::Session;
use crate::watch::Watch;

impl<W: Watch> Session<'_, W> {
    /// `update-token`, and then `propagate-workspace-tokens`. With a token that is not there, `create-token`.
    pub(crate) fn token(&mut self, set: &str, name: &str, value: &str, kind: Option<&str>, description: Option<&str>) -> Result<()> {
        let library = Keyword::new("tokens-lib");
        let mut tokens = self.open.file().data(library);
        let found = find(&tokens, "penpot/token-set", set).with_context(|| format!("no set of tokens {set}"))?;
        let old = find(&found, "penpot/token", name);
        let attributes = match &old {
            Some(old) => {
                let same = kind.is_none_or(|kind| kind_of(kind).is_some_and(|kind| old.get(kw::TYPE).as_keyword() == Some(Keyword::new(kind))));
                ensure!(same, "a token does not change its type: remove it and make it again");
                old.clone()
            }
            None => new_token(&found, name, value, kind.context("type is missing")?, self.open.time)?,
        };
        let mut attributes: Map = attributes.as_map().cloned().unwrap_or_default();
        attributes.set(Keyword::new("value"), value);
        if let Some(description) = description {
            attributes.set(Keyword::new("description"), description);
        }
        let change = Value::map([
            (Keyword::new("set-id"), found.get(kw::ID)),
            (Keyword::new("token-id"), attributes.get(kw::ID).clone()),
            (Keyword::new("attrs"), Value::Map(attributes.into())),
        ]);
        set_token(&mut tokens, &change)?;
        self.change_data(|data| {
            put(data, &[library.into()], tokens);
            Ok(())
        })?;
        self.active = None;
        if old.is_none() {
            self.check_value(name, value)?;
        }
        self.write_tokens()
    }

    /// Penpot does not take a new token without a value that can be worked out.
    fn check_value(&self, name: &str, value: &str) -> Result<()> {
        let tokens = active_tokens(&self.open.files, self.open.id)?.unwrap_or_default();
        if !tokens.iter().any(|token| token.name == name) {
            ensure!(
                !value.contains('{'),
                "a new token that names another one in a set that is not on is not done yet"
            );
            return Ok(());
        }
        match resolve(&tokens)?.remove(name) {
            Some(Outcome::Value(_)) => Ok(()),
            Some(Outcome::Refused(why)) => bail!("the token {name}: {why}"),
            _ => bail!("the token {name} has no value with \"{value}\""),
        }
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

    /// Writes values of tokens in the layers of the open page, and the renderer knows them.
    pub(crate) fn put_values(
        &mut self,
        page: usize,
        write: impl FnOnce(&Objects, &mut Objects) -> penpot_sync_engine::refused::Result<Written>,
    ) -> Result<Written> {
        let written = self.put_unseen(page, write)?;
        self.show_values(page)?;
        Ok(written)
    }

    pub(crate) fn show_values(&mut self, page: usize) -> Result<()> {
        self.open.bring_fonts()?;
        self.open.stage.update(&self.open.pages[page].objects)
    }

    /// The same when more values come at once: nothing is drawn with a half of them, nor its fonts are needed.
    pub(crate) fn put_unseen(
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
        Ok(written)
    }
}

/// `dtcg-token-type->token-type`, without the ones whose values are not one text.
fn kind_of(said: &str) -> Option<&'static str> {
    Some(match said {
        "boolean" => "boolean",
        "borderRadius" => "border-radius",
        "color" => "color",
        "dimension" => "dimensions",
        "fontSizes" | "fontSize" => "font-size",
        "fontWeights" | "fontWeight" => "font-weight",
        "letterSpacing" => "letter-spacing",
        "number" => "number",
        "opacity" => "opacity",
        "other" => "other",
        "rotation" => "rotation",
        "sizing" => "sizing",
        "spacing" => "spacing",
        "string" => "string",
        "borderWidth" => "stroke-width",
        "textCase" => "text-case",
        "textDecoration" => "text-decoration",
        _ => return None,
    })
}

/// `token-name-validation-regex`
fn is_name(name: &str) -> bool {
    let letter = |letter: char| letter.is_ascii_alphanumeric() || "$_-".contains(letter);
    !name.starts_with('$') && name.split('.').all(|part| !part.is_empty() && part.chars().all(letter))
}

/// The names of the tokens of a set.
fn names(value: &Value, found: &mut Vec<String>) {
    match value {
        Value::Tagged(tagged) if &*tagged.0 == "penpot/token" => found.extend(tagged.1.get(kw::NAME).as_text().map(str::to_owned)),
        Value::Tagged(tagged) => names(&tagged.1, found),
        Value::Map(map) => map.iter().for_each(|(_, inside)| names(inside, found)),
        other => other.items().unwrap_or_default().iter().for_each(|inside| names(inside, found)),
    }
}

/// `make-token`, with the checks of `make-token-schema`.
fn new_token(set: &Value, name: &str, value: &str, kind: &str, time: i64) -> Result<Value> {
    let kind = kind_of(kind).with_context(|| format!("a new token of the type {kind} is not done yet"))?;
    ensure!(is_name(name), "that is not the name of a token: {name}");
    ensure!(!value.trim().is_empty(), "value is missing");
    let mut taken = Vec::new();
    names(set, &mut taken);
    let inside = |one: &str, other: &str| one.strip_prefix(other).is_some_and(|rest| rest.starts_with('.'));
    if let Some(other) = taken.iter().find(|other| inside(name, other) || inside(other, name)) {
        bail!("a token cannot be called {name} when there is another one called {other}");
    }
    Ok(Value::map([
        (kw::ID, next_id().into()),
        (kw::NAME, name.into()),
        (kw::TYPE, Keyword::new(kind).into()),
        (Keyword::new("description"), "".into()),
        (kw::MODIFIED_AT, Value::Date(time)),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_token_does_not_hide_another_one() {
        let token = Value::map([(kw::NAME, "size.card".into())]);
        let set = Value::vector(vec![Value::Tagged(std::sync::Arc::new(("penpot/token".into(), token)))]);
        let new = |name: &str| new_token(&set, name, "12", "sizing", 0);
        assert_eq!(new("size.button").unwrap().get(kw::TYPE).as_keyword(), Some(Keyword::new("sizing")));
        assert!(new("size.card.small").is_err());
        assert!(new("size").is_err());
        assert!(new("size..one").is_err());
        assert!(new_token(&set, "one", "12", "shadow", 0).is_err());
    }
}
