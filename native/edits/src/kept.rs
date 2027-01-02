// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.
//! What the operations of a step asked for and Penpot takes away while it does the rest, put again after them: `kept.cljs` of the program, and the places
//! of the pieces of a copy.

use std::sync::Arc;

use anyhow::{Context, Result, bail};
use penpot_checks::design::Design;
use penpot_checks::keep::outermost::outermost;
use penpot_checks::keep::own_places::moved;
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::model::{Objects, tree};
use penpot_sync_engine::value::{Rect, Value};
use penpot_update::frames::change;
use rustc_hash::FxHashSet;

use crate::commit::By;
use crate::giving::attributes;
use crate::operation::Operation;
use crate::properties::key;
use crate::session::Session;
use crate::updating::Touches;
use crate::watch::Watch;

/// Less than this is the same length.
const SAME: f64 = 0.02;
const MOST_TIMES: usize = 4;

/// A token that somebody asked for: in which layer, and what it gives.
#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
    layer: Uuid,
    attribute: Keyword,
    token: String,
}

/// `slipped`: the tokens of the sizes that a layer lost while it has the same size.
fn slipped(before: &Objects, after: &Objects, named: &[Uuid]) -> Vec<(Uuid, Vec<(Keyword, Value)>)> {
    let names = key("applied-tokens");
    let one = |id: Uuid| {
        let (was, is) = (before.get(id)?, after.get(id)?);
        if Arc::ptr_eq(was, is) || named.contains(&id) {
            return None;
        }
        let (had, has) = (was.get(names), is.get(names));
        let (size, size_now) = (was.selrect()?, is.selrect()?);
        let sides = [(kw::WIDTH, size.width, size_now.width), (kw::HEIGHT, size.height, size_now.height)];
        let lost = sides
            .into_iter()
            .filter(|(side, was, is)| had.get(*side).truthy() && !has.get(*side).truthy() && (was - is).abs() < SAME);
        let lost: Vec<_> = lost.map(|(side, ..)| (side, had.get(side))).collect();
        (!lost.is_empty()).then_some((id, lost))
    };
    after.ids().filter_map(one).collect()
}

impl<W: Watch> Session<'_, W> {
    fn named(&self, operation: &Operation) -> Vec<Uuid> {
        let id = |id: &String| self.names.get(id).copied().or_else(|| Uuid::parse(id));
        operation.layers().into_iter().filter_map(id).collect()
    }

    /// `give-back!`
    pub(crate) fn give_back(&mut self, before: &[Objects], operation: &Operation) -> Result<()> {
        if matches!(operation, Operation::Token { .. } | Operation::Remove { .. }) {
            return Ok(());
        }
        let named = self.named(operation);
        let pages = self.open.pages.iter().zip(before);
        let back: Vec<_> = pages.map(|(page, before)| slipped(before, &page.objects, &named)).collect();
        for (page, back) in back.into_iter().enumerate().filter(|(_, back)| !back.is_empty()) {
            self.go_to(page)?;
            let ids: Vec<Uuid> = back.iter().map(|(id, _)| *id).collect();
            self.update_as(Touches::No, &ids, &[], |layer, _| {
                let Some((_, tokens)) = back.iter().find(|(id, _)| *id == layer.id()) else {
                    return Ok(());
                };
                let mut names = layer.get(key("applied-tokens")).as_map().cloned().unwrap_or_default();
                tokens.iter().for_each(|(side, token)| names.set(*side, token.clone()));
                layer.set(key("applied-tokens"), Value::Map(names.into()));
                Ok(())
            })?;
            self.settle()?;
        }
        Ok(())
    }

    fn token_of(&self, layer: Uuid, attribute: Keyword) -> Option<Value> {
        let mut pages = self.open.pages.iter();
        let layer = pages.find_map(|page| page.objects.get(layer))?;
        Some(layer.get(key("applied-tokens")).get(attribute))
    }

    fn has(&self, asked: &Asked) -> bool {
        self.token_of(asked.layer, asked.attribute)
            .is_some_and(|token| token.as_text() == Some(&asked.token))
    }

    /// `kept/after`: the tokens that are still asked for after one more operation.
    pub(crate) fn still_asked(&self, asked: &mut Vec<Asked>, operation: &Operation) -> Result<()> {
        let named = self.named(operation);
        let inside = |id: Uuid| {
            let mut pages = self.open.pages.iter().map(|page| &page.objects);
            let objects = pages.find(|objects| objects.contains(id));
            objects.is_some_and(|objects| tree::parent_ids(objects, id).iter().any(|parent| named.contains(parent)))
        };
        let chosen = |id: Uuid| match operation {
            Operation::Token { .. } => true,
            Operation::Remove { .. } => named.contains(&id) || inside(id),
            _ => named.contains(&id),
        };
        asked.retain(|asked| self.has(asked) || !chosen(asked.layer));
        for (token, given) in operation.tokens() {
            for attribute in attributes(given)? {
                for layer in &named {
                    let token = token.clone();
                    let one = Asked {
                        layer: *layer,
                        attribute,
                        token,
                    };
                    if self.has(&one) {
                        asked.retain(|known| (known.layer, known.attribute) != (one.layer, one.attribute));
                        asked.push(one);
                    }
                }
            }
        }
        Ok(())
    }

    fn lost(&self, asked: &[Asked]) -> Vec<Asked> {
        let gone = |asked: &&Asked| self.token_of(asked.layer, asked.attribute).is_some() && !self.has(asked);
        asked.iter().filter(gone).cloned().collect()
    }

    /// `keep-tokens!`
    pub(crate) fn keep_tokens(&mut self, asked: &[Asked]) -> Result<()> {
        for one in self.lost(asked) {
            let layer = self.layer(&one.layer.to_string())?;
            self.give(layer, &one.token, &[one.attribute])?;
            self.settle()?;
        }
        if let Some(one) = self.lost(asked).first() {
            let Asked { attribute, token, .. } = one;
            bail!(
                "the token {token} does not stay in the {}: another operation takes it off",
                attribute.name()
            );
        }
        Ok(())
    }

    /// `keep-own-places!`. `asked`: the layers whose place somebody chose.
    pub(crate) fn keep_own_places(&mut self, before: &[Objects], asked: &FxHashSet<Uuid>) -> Result<()> {
        let odd = |was: &Objects, now: &Objects, design: &Design| -> Vec<(Uuid, Rect)> {
            let places = moved(was, now, design, asked).into_iter();
            places
                .map(|place| (place.layer, Rect::make(place.x, place.y, place.width, place.height)))
                .collect()
        };
        for page in 0..self.open.pages.len() {
            let was = before.get(page).context("a page is not there")?;
            if odd(was, &self.open.pages[page].objects, &self.open.design()?).is_empty() {
                continue;
            }
            self.go_to(page)?;
            for _ in 0..MOST_TIMES {
                let changes = outermost(self.open.now(), &odd(was, self.open.now(), &self.open.design()?));
                if changes.is_empty() {
                    break;
                }
                let group = self.history.new_group();
                let heard = self.heard.len();
                self.commit(By::Edit, group, |session| {
                    let (stage, mut layers) = session.open.split(page);
                    change(stage, &mut layers, &changes)
                })?;
                self.heard.truncate(heard);
                self.end()?;
            }
        }
        Ok(())
    }
}
