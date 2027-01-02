// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Whether a part of a write is on the server: `there?` of `penpot-cli.history`.

use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::value::Value;
use rustc_hash::FxHashMap;

use super::quiet::changed;
use super::{Delta, Pair};
use crate::same::{FAR, same};
use crate::state::State;

/// The layers of a part, each one with its page.
pub type Part = Vec<(Uuid, Uuid)>;

/// Whether a layer is as it had to end.
fn has_ended(now: &State, page: Uuid, layer: Uuid, pair: &Pair) -> bool {
    let there = now.page(page).and_then(|page| page.layers.get(layer));
    if pair.before.is_nil() || pair.after.is_nil() {
        return pair.after.is_nil() == there.is_none();
    }
    let Some(there) = there else { return false };
    let mut ours = changed(&pair.before, &pair.after).into_iter().filter(|key| *key != kw::POSITION_DATA);
    ours.all(|key| same(&pair.after.get(key), &there.get(key), FAR))
}

impl Delta {
    /// How many of the parts are there, one after another: of each one, every layer that changed is there as it had to end.
    pub fn parts_there(&self, now: &State, parts: &[Part]) -> usize {
        let of_page = |page: &super::PageDelta| page.id;
        let pairs: FxHashMap<(Uuid, Uuid), &Pair> = self
            .pages
            .iter()
            .flat_map(|page| page.layers.iter().map(move |(id, pair)| ((of_page(page), *id), pair)))
            .collect();
        let is_there = |part: &&Part| {
            let mut changed = part.iter().filter_map(|place| Some((place, pairs.get(place)?)));
            changed.all(|((page, layer), pair)| has_ended(now, *page, *layer, pair))
        };
        parts.iter().take_while(is_there).count()
    }
}

/// The layers that a list of changes says.
pub fn part_of(changes: &[Value]) -> Part {
    let place = |change: &Value| Some((change.get(kw::PAGE_ID).as_uuid()?, change.get(kw::ID).as_uuid()?));
    changes.iter().filter_map(place).collect()
}
