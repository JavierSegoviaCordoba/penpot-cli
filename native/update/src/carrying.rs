// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What a person had put in a layer that its component has made again goes to the new one: `carry!` of `penpot-cli.carrying`.

use anyhow::Result;
use penpot_checks::design::Design;
use penpot_checks::keep::carried::{Carried, Held};
use penpot_checks::plain::base_name;
use penpot_renderer::page::{lay_out_boards, resize_texts};
use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::component::touched_group;
use penpot_sync_engine::model::{Objects, tree};
use penpot_sync_engine::value::Shape;
use serde::Deserialize;

use crate::by_hand::{edit, show};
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
                show(&mut layers, *to, was.get(kw::HIDDEN).truthy())?;
                shown.push(*to);
            }
            match held {
                Held::Words => {
                    let (said, content) = (words(&was.get(kw::CONTENT)), now.get(kw::CONTENT));
                    if said != words(&content) {
                        let content = with_words(&content, &said);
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

fn changes_seen(was: &Shape, now: &Shape) -> bool {
    touched_group(was, kw::VISIBILITY_GROUP) && was.get(kw::HIDDEN).truthy() != now.get(kw::HIDDEN).truthy()
}

/// Whether something new that is around it is hidden.
fn is_covered(old: &Objects, new: &Objects, id: Uuid) -> bool {
    let is_hidden = |id: &Uuid| new.get(*id).is_some_and(|layer| layer.get(kw::HIDDEN).truthy());
    tree::parent_ids(new, id).iter().any(|parent| !old.contains(*parent) && is_hidden(parent))
}
