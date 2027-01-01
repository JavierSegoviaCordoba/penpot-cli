// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The values of the tokens of a file, read once for all its pages.

use std::collections::HashMap;

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::model::Files;
use penpot_sync_engine::refused::{Refused, Result};
use penpot_sync_engine::value::{NIL, Value};

use super::guides::{self, Guide};
use crate::color::Color;
use crate::fonts::Fonts;
use crate::library::active_tokens;
use crate::order::of_value;
use crate::resolve::{Outcome, resolve};

pub struct Active {
    pub(super) fonts: Fonts,
    /// Each different value once, with its hash. The first one is the nil of the tokens that have an error.
    values: Vec<(Value, i32)>,
    /// The place of the value of each token, or why it is not known.
    tokens: HashMap<String, Result<usize>>,
    /// The pages whose background changes, and the colour that they get.
    backgrounds: HashMap<Uuid, String>,
    guides: HashMap<Uuid, Vec<Guide>>,
}

impl Active {
    /// `None` when Penpot has no tokens to write in the file.
    pub fn of(files: &Files, file: Uuid, fonts: &Fonts) -> Result<Option<Self>> {
        let Some(tokens) = active_tokens(files, file)? else { return Ok(None) };
        let mut active = Self {
            fonts: fonts.clone(),
            values: vec![(NIL.clone(), 0)],
            tokens: HashMap::new(),
            backgrounds: HashMap::new(),
            guides: HashMap::new(),
        };
        let mut by_hash: HashMap<i32, Vec<usize>> = HashMap::new();
        let mut names = Vec::new();
        for (name, outcome) in resolve(&tokens)? {
            names.push((name, outcome));
        }
        for (name, outcome) in names {
            let place = match outcome {
                Outcome::Errors(_) => Ok(0),
                Outcome::Refused(reason) => Err(Refused::new(format!("the token \"{name}\": {reason}"))),
                Outcome::Value(parsed) => active.place(parsed.value, &mut by_hash),
            };
            active.tokens.insert(name, place);
        }
        if let Some(pages) = files[&file].data(kw::PAGES_INDEX).as_map() {
            for (id, page) in pages.iter() {
                let Some(id) = id.as_uuid() else { continue };
                active.guides.insert(id, guides::read(page)?);
                if let Some(color) = active.background(page)? {
                    active.backgrounds.insert(id, color);
                }
            }
        }
        Ok(Some(active))
    }

    fn place(&mut self, value: Value, by_hash: &mut HashMap<i32, Vec<usize>>) -> Result<usize> {
        if value.is_nil() {
            return Ok(0);
        }
        let hash = of_value(&value).ok_or_else(|| Refused::new("a token has a value whose place in a map is not known"))?;
        let same = by_hash.entry(hash).or_default();
        if let Some(at) = same.iter().find(|at| self.values[**at].0 == value) {
            return Ok(*at);
        }
        self.values.push((value, hash));
        same.push(self.values.len() - 1);
        Ok(self.values.len() - 1)
    }

    /// The place of the value of a token. `None` when no set that is on has it.
    pub(super) fn token(&self, name: &str) -> Result<Option<usize>> {
        self.tokens.get(name).cloned().transpose()
    }

    pub(super) fn value(&self, place: usize) -> &Value {
        &self.values[place].0
    }

    pub(super) fn hash_of(&self, place: usize) -> i32 {
        self.values[place].1
    }

    /// `update-canvas-background`: the colour of the token of a page, when it is not the one that the page has.
    fn background(&self, page: &Value) -> Result<Option<String>> {
        let name = page.get(Keyword::new("background-token"));
        let Some(name) = name.as_text() else { return Ok(None) };
        let Some(place) = self.token(name)? else { return Ok(None) };
        let color = self.value(place).as_text().and_then(Color::read_valid).map(Color::to_hex);
        let now = page.get(Keyword::new("background"));
        Ok(color.filter(|color| now.as_text() != Some(color)))
    }

    pub(super) fn guides_of(&self, page: Uuid) -> &[Guide] {
        self.guides.get(&page).map_or(&[], Vec::as_slice)
    }

    pub(super) fn background_of(&self, page: Uuid) -> Option<String> {
        self.backgrounds.get(&page).cloned()
    }
}
