// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The same delta the other way, and with it how each layer ends, said once: `turned` and `forward` of `penpot-cli.history`.

use anyhow::Result;
use penpot_sync_engine::cljs::Uuid;
use penpot_sync_engine::value::Value;

use super::{Delta, How, PageDelta, Pair};
use crate::state::State;

fn turn(pairs: &[(Uuid, Pair)]) -> Vec<(Uuid, Pair)> {
    pairs.iter().map(|(id, pair)| (*id, pair.turned())).collect()
}

impl Delta {
    pub fn turned(&self) -> Self {
        let page = |page: &PageDelta| PageDelta {
            id: page.id,
            name: page.name.clone(),
            layers: turn(&page.layers),
            own: page.own.as_ref().map(Pair::turned),
        };
        Self {
            pages: self.pages.iter().map(page).collect(),
            new: self.gone.clone(),
            gone: self.new.clone(),
            order: self.order.as_ref().map(Pair::turned),
            by_id: self.by_id.each_ref().map(|pairs| turn(pairs)),
            whole: self.whole.iter().map(|(key, pair)| (*key, pair.turned())).collect(),
        }
    }

    /// The changes that take `before` to the state after this delta.
    pub fn forward(&self, before: &State) -> Result<Vec<Value>> {
        Ok(self.turned().back(before, How::Exact)?.changes)
    }
}
