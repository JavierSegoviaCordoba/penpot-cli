// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What a person had put in a layer that its component has made again goes to the new one: `carry!` of `penpot-cli.carrying`.

use anyhow::Result;
use penpot_checks::design::Design;
use penpot_checks::keep::carried::{Carried, Held};
use penpot_checks::plain::base_name;
use penpot_renderer::page::{lay_out_boards, resize_texts};
use penpot_sync_engine::apply::apply;
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::component::{has_any_layout, touched_group};
use penpot_sync_engine::model::{Action, Objects, Operation, tree};
use penpot_sync_engine::text::get_diff_attrs;
use penpot_sync_engine::value::Shape;
use serde::Deserialize;

use crate::layers::Layers;
use crate::open::Open;
use crate::stopped::Stopped;
use crate::words::{with_words, words};

/// What is kept.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Keep {
    Text,
    Component,
    Hidden,
}

/// The components go first and twice, as one can have another one inside.
const ROUNDS: [(Keep, Held); 4] = [
    (Keep::Component, Held::Component),
    (Keep::Component, Held::Component),
    (Keep::Text, Held::Words),
    (Keep::Hidden, Held::Hidden),
];

impl Open<'_> {
    /// `before`: the file before the sync.
    ///
    /// The layers of before that have their place.
    pub fn carry(&mut self, before: &Design, keep: &[Keep]) -> Result<Vec<Uuid>> {
        let mut carried = Carried::default();
        for (_, held) in ROUNDS.into_iter().filter(|(kind, _)| keep.contains(kind)) {
            for page in 0..self.pages.len() {
                let Some(old) = before.page(self.id, self.pages[page].id) else {
                    continue;
                };
                let pairs = carried.next(old, &self.pages[page].objects, held);
                if !pairs.is_empty() {
                    self.go_to(page)?;
                    self.carry_pairs(old, &pairs, held, keep.contains(&Keep::Hidden))?;
                }
            }
        }
        Ok(carried.done().collect())
    }

    fn carry_pairs(&mut self, old: &Objects, pairs: &[(Uuid, Uuid)], held: Held, keeps_hidden: bool) -> Result<()> {
        let new = self.now().clone();
        let (stage, mut layers) = self.split(self.page);
        let (mut shown, mut texts) = (Vec::new(), Vec::new());
        for (from, to) in pairs {
            let (Some(was), Some(now)) = (old.get(*from), new.get(*to)) else {
                continue;
            };
            if keeps_hidden && changes_seen(was, now) && !is_covered(old, &new, *to) {
                check_parent(&new, now)?;
                edit(&mut layers, *to, kw::HIDDEN, was.get(kw::HIDDEN).truthy().into())?;
                shown.push(*to);
            }
            match held {
                Held::Words => {
                    let (said, content) = (words(&was.get(kw::CONTENT)), now.get(kw::CONTENT));
                    if said != words(&content) {
                        let content = with_words(&content, &said);
                        check_tokens(now, &get_diff_attrs(&now.get(kw::CONTENT), &content)?)?;
                        edit(&mut layers, *to, kw::CONTENT, content)?;
                        texts.push(*to);
                    }
                }
                Held::Component if was.get(kw::COMPONENT_ID) != now.get(kw::COMPONENT_ID) => {
                    return Err(Stopped::unsupported(format!(
                        "somebody swapped the piece {from} (\"{}\"), its component has made that place again in {to}, and to swap it there is not done yet",
                        base_name(was)
                    )));
                }
                Held::Component | Held::Hidden => {}
            }
        }
        stage.update(layers.objects)?;
        lay_out_boards(stage, &mut layers, &shown)?;
        resize_texts(stage, &mut layers, &texts)?;
        self.write_positions()
    }
}

/// As when a person does it: the layer of a copy says that it is not as its component.
fn edit(layers: &mut Layers, id: Uuid, attribute: Keyword, value: penpot_sync_engine::value::Value) -> Result<()> {
    let operation = Operation::Set {
        attribute,
        value,
        ignore_touched: Some(false),
        ignore_geometry: Some(false),
    };
    let operations = vec![operation];
    apply(layers.objects, &Action::Modify { id, operations })?;
    *layers.changed = true;
    if attribute == kw::CONTENT {
        layers.texts.insert(id);
    }
    Ok(())
}

fn changes_seen(was: &Shape, now: &Shape) -> bool {
    touched_group(was, kw::VISIBILITY_GROUP) && was.get(kw::HIDDEN).truthy() != now.get(kw::HIDDEN).truthy()
}

/// Whether something new that is around it is hidden.
fn is_covered(old: &Objects, new: &Objects, id: Uuid) -> bool {
    let is_hidden = |id: &Uuid| new.get(*id).is_some_and(|layer| layer.get(kw::HIDDEN).truthy());
    tree::parent_ids(new, id).iter().any(|parent| !old.contains(*parent) && is_hidden(parent))
}

/// `fix-hug-parents-sizing`, when it could have something to do.
fn check_parent(objects: &Objects, layer: &Shape) -> Result<()> {
    let Some(parent) = layer.parent_id().and_then(|parent| objects.get(parent)) else {
        return Ok(());
    };
    let is = |layer: &Shape, side: Keyword, value: Keyword| layer.get(side).as_keyword() == Some(value);
    let children = || parent.children().iter().filter_map(|id| objects.get(*id));
    let collapses = |side: &Keyword| is(parent, *side, kw::AUTO) && children().any(|child| is(child, *side, kw::FILL));
    if has_any_layout(parent) && [kw::LAYOUT_ITEM_H_SIZING, kw::LAYOUT_ITEM_V_SIZING].iter().any(collapses) {
        return Err(Stopped::unsupported(format!(
            "the layer {} (\"{}\") is hidden or shown again in a board that takes the size of what fills it, and what its sizes become is not done yet",
            layer.id(),
            base_name(layer)
        )));
    }
    Ok(())
}

fn check_tokens(layer: &Shape, attributes: &[Keyword]) -> Result<()> {
    let has_tokens = layer.get(kw::APPLIED_TOKENS).as_map().is_some_and(|tokens| !tokens.is_empty());
    if has_tokens && !attributes.is_empty() {
        return Err(Stopped::unsupported(format!(
            "the words that a person wrote go to the text {} (\"{}\"), that has several styles and tokens, and which tokens stay is not done yet",
            layer.id(),
            base_name(layer)
        )));
    }
    Ok(())
}
