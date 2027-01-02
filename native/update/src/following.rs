// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The layers of the copies take the styles, the tokens and the sizes that their components say: `follow!` of `penpot-cli.following`.

use anyhow::Result;
use penpot_checks::keep::follow::{Wanted, wanted};
use penpot_sync_engine::cljs::Uuid;
use penpot_sync_engine::value::{Map, Shape};
use rustc_hash::FxHashSet;

use crate::faults::Verify;
use crate::mending::Mend;
use crate::open::Open;

pub struct Followed {
    page: Uuid,
    layer: Uuid,
    wanted: Wanted,
}

impl Mend for Followed {
    fn page(&self) -> Uuid {
        self.page
    }

    fn layer(&self) -> Uuid {
        self.layer
    }

    fn size(&self) -> &Map {
        &self.wanted.size
    }

    fn mended(&self, layer: &Shape) -> Result<Shape> {
        Ok(self.wanted.mended(layer)?)
    }
}

impl Open<'_> {
    /// The layers that did not follow. `rules`: the ones of the design.
    pub fn follow(&mut self, rules: &Verify) -> Result<FxHashSet<Uuid>> {
        let page_of = |layer: Uuid| self.pages.iter().find(|page| page.objects.contains(layer)).map(|page| page.id);
        let all: Vec<Followed> = wanted(&self.faults(rules)?.faults)
            .into_iter()
            .filter_map(|(layer, wanted)| {
                Some(Followed {
                    page: page_of(layer)?,
                    layer,
                    wanted,
                })
            })
            .collect();
        let layers = all.iter().map(|one| one.layer).collect();
        self.mend(all)?;
        Ok(layers)
    }
}
