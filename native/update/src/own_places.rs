// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The pieces that an update moved in their frames go where they were, or where their component says: `keep-own-places!` of `penpot-cli.laying-out`.

use anyhow::Result;
use penpot_checks::design::Design;
use penpot_checks::keep::own_places::moved;
use penpot_sync_engine::cljs::Uuid;
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::value::Rect;
use rustc_hash::FxHashSet;

use crate::open::Open;

fn odd(before: &Objects, now: &Objects, design: &Design) -> Vec<(Uuid, Rect)> {
    let places = moved(before, now, design, &FxHashSet::default());
    places
        .into_iter()
        .map(|place| (place.layer, Rect::make(place.x, place.y, place.width, place.height)))
        .collect()
}

impl Open<'_> {
    /// `before`: the file before the sync.
    pub fn keep_own_places(&mut self, before: &Design) -> Result<()> {
        for page in 0..self.pages.len() {
            let leaf = &self.pages[page];
            let Some(was) = before.page(self.id, leaf.id).filter(|_| leaf.changed) else {
                continue;
            };
            if odd(was, &leaf.objects, &self.design()?).is_empty() {
                continue;
            }
            self.go_to(page)?;
            self.put_in_place(|now, design| odd(was, now, design))?;
        }
        Ok(())
    }
}
