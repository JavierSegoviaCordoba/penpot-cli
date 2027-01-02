// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A layer that gets tokens: the operation `set`, with `token!` and `lay-out-around!` of the program.

use anyhow::{Context, Result, bail};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::component::has_any_layout;
use penpot_sync_engine::model::tree;
use penpot_tokens::write::{Active, Given};
use penpot_update::open::Leaf;
use serde_json::Value as Json;

use crate::commit::By;
use crate::operation::Set;
use crate::session::Session;
use crate::watch::Watch;

/// The names of the plugins for some attributes: `token-attr-plugin->token-attr`.
const PLUGIN: [(&str, &str); 13] = [
    ("border-radius-top-left", "r1"),
    ("border-radius-top-right", "r2"),
    ("border-radius-bottom-right", "r3"),
    ("border-radius-bottom-left", "r4"),
    ("padding-top", "p1"),
    ("padding-right", "p2"),
    ("padding-bottom", "p3"),
    ("padding-left", "p4"),
    ("margin-top", "m1"),
    ("margin-right", "m2"),
    ("margin-bottom", "m3"),
    ("margin-left", "m4"),
    ("font-families", "font-family"),
];

const MOST_IN_ORDER: usize = 8;

/// `expand-token-attrs`
fn attributes(asked: &Json) -> Result<Vec<Keyword>> {
    let one = std::slice::from_ref(asked);
    let mut found: Vec<Keyword> = Vec::new();
    for name in asked.as_array().map_or(one, Vec::as_slice) {
        let name = name.as_str().context("the attributes of a token are names")?;
        if name == "stroke-width" {
            bail!("a token for the four sides of a line is not done yet: say them one by one");
        }
        let name = PLUGIN.iter().find(|(plugin, _)| *plugin == name).map_or(name, |(_, own)| *own);
        let name = Keyword::new(name);
        if !found.contains(&name) {
            found.push(name);
        }
    }
    if found.len() > MOST_IN_ORDER {
        bail!("a token that gives so many values at once is not done yet: say them in several operations");
    }
    Ok(found)
}

/// The page takes one kind of value in each event.
fn kind(attribute: Keyword) -> &'static str {
    match attribute.name() {
        "r1" | "r2" | "r3" | "r4" => "radius",
        "p1" | "p2" | "p3" | "p4" => "padding",
        "m1" | "m2" | "m3" | "m4" => "margin",
        "row-gap" | "column-gap" => "gap",
        "width" | "height" => "size",
        name if name.starts_with("stroke-width") => "stroke",
        name if name.starts_with("layout-item") => "limits",
        name => name,
    }
}

/// What can move the layers that are around.
fn moves(kind: &str) -> bool {
    matches!(kind, "padding" | "margin" | "gap" | "size" | "limits")
}

impl<W: Watch> Session<'_, W> {
    pub(crate) fn set(&mut self, set: &Set) -> Result<()> {
        if set.tokens.is_empty() {
            bail!("no change given");
        }
        let id = self.layer(&set.id)?;
        for (token, asked) in &set.tokens {
            self.give(id, token, &attributes(asked)?)?;
            self.settle()?;
        }
        Ok(())
    }

    /// `token!`
    fn give(&mut self, id: Uuid, token: &str, attributes: &[Keyword]) -> Result<()> {
        let mut kinds: Vec<(&str, Vec<Keyword>)> = Vec::new();
        for attribute in attributes {
            let kind = kind(*attribute);
            match kinds.iter_mut().find(|(known, _)| *known == kind) {
                Some((_, attributes)) => attributes.push(*attribute),
                None => kinds.push((kind, vec![*attribute])),
            }
        }
        let names = self
            .open
            .now()
            .get(id)
            .context("the layer is not there")?
            .get(Keyword::new("applied-tokens"));
        kinds.retain(|(_, attributes)| !attributes.iter().all(|attribute| names.get(*attribute).as_text() == Some(token)));
        for (_, attributes) in &kinds {
            self.give_kind(id, token, attributes)?;
        }
        if kinds.iter().any(|(kind, _)| moves(kind)) {
            self.settle()?;
            self.lay_out_around(id);
        }
        Ok(())
    }

    /// `apply-token`
    fn give_kind(&mut self, id: Uuid, token: &str, attributes: &[Keyword]) -> Result<()> {
        let active = Active::of(&self.open.files, self.open.id, self.fonts)?.context("the file has no active theme, so its tokens have no value")?;
        let objects = self.open.now();
        let layer = objects.get(id).context("the layer is not there")?;
        if layer.get(kw::SHAPE_REF).truthy() {
            bail!("a token for a layer of a copy is not done yet");
        }
        let parent = layer.parent_id().and_then(|parent| objects.get(parent));
        let given = Given::new(
            &self.open.files,
            self.open.id,
            &active,
            token,
            attributes,
            layer,
            parent.map(|parent| parent.as_ref()),
        )?;
        let group = self.history.new_group();
        let page = self.open.page;
        self.commit(By::Edit, group, |session| {
            given.name(&mut session.open.pages[page].objects)?;
            session.open.stage.update(&session.open.pages[page].objects)
        })?;
        let mut asked = None;
        self.commit(By::Edit, group, |session| {
            let Leaf { objects, guides, .. } = &mut session.open.pages[page];
            let current = objects.clone();
            let written = given.write(&active, &current, objects)?;
            for id in &written.changed {
                if let (Some(before), Some(after)) = (current.get(*id), objects.get(*id)) {
                    guides.follow(before, after);
                }
            }
            let is_text = |id: &Uuid| objects.get(*id).is_some_and(|layer| layer.kind() == Some(kw::TEXT));
            session.open.texts.extend(written.changed.iter().copied().filter(is_text));
            session.open.bring_fonts()?;
            session.open.stage.update(&session.open.pages[page].objects)?;
            asked = Some(written);
            Ok(())
        })?;
        let asked = asked.context("the token was not written")?;
        self.lay_out_later(None, asked.boards);
        self.measure_later(&asked.texts, None, false);
        Ok(())
    }

    /// `lay-out-around!`
    fn lay_out_around(&mut self, id: Uuid) {
        let objects = self.open.now();
        let around = std::iter::once(id).chain(tree::parent_ids(objects, id));
        let boards = around.filter(|id| objects.get(*id).is_some_and(|layer| has_any_layout(layer)));
        let boards = boards.collect();
        self.lay_out_later(None, boards);
    }

    /// A layer by its id, with its page open.
    pub(crate) fn layer(&mut self, id: &str) -> Result<Uuid> {
        let named = self.names.get(id).copied();
        let id = named.or_else(|| Uuid::parse(id)).context("that is not the id of a layer")?;
        let mut pages = self.open.pages.iter();
        let page = pages.position(|page| page.objects.contains(id)).context("no layer with that id")?;
        self.go_to(page)?;
        Ok(id)
    }

    /// `goto!`
    pub(crate) fn go_to(&mut self, page: usize) -> Result<()> {
        if page == self.open.page {
            return Ok(());
        }
        self.end()?;
        let group = self.history.new_group();
        self.commit(By::Lines, group, |session| session.open.go_to(page))?;
        self.heard.clear();
        Ok(())
    }
}
