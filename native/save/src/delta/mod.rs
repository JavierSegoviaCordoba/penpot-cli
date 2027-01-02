// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What is different from a state of a file to another one, layer by layer: `delta` of `penpot-cli.history`. It is what the history keeps of a write.

pub mod back;
mod between;
pub mod part;
mod quiet;
mod transit;
mod turned;

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::value::Value;

pub(crate) use back::conflict_names;
pub use back::{Back, Conflict, How};
pub use between::not_said;
pub(crate) use quiet::changed;

/// Something before and after. A nil is not there.
#[derive(Clone, Debug, PartialEq)]
pub struct Pair {
    pub before: Value,
    pub after: Value,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PageDelta {
    pub id: Uuid,
    pub name: Value,
    pub layers: Vec<(Uuid, Pair)>,
    /// What a page has that is not its layers, as maps with the keys of `PAGE_KEPT`.
    pub own: Option<Pair>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Delta {
    pub pages: Vec<PageDelta>,
    /// Whole pages.
    pub new: Vec<(Uuid, Value)>,
    pub gone: Vec<(Uuid, Value)>,
    /// The order of the pages.
    pub order: Option<Pair>,
    /// For each of `BY_ID`, what changed by its id.
    pub by_id: [Vec<(Uuid, Pair)>; 3],
    /// What of `WHOLE` changed.
    pub whole: Vec<(Keyword, Pair)>,
}

pub const BY_ID: [Keyword; 3] = [kw::COMPONENTS, kw::COLORS, kw::TYPOGRAPHIES];

pub const PAGE_KEPT: [&str; 9] = [
    "name",
    "background",
    "background-token",
    "pixel-grid-color",
    "pixel-grid-opacity",
    "flows",
    "guides",
    "default-grids",
    "plugin-data",
];

pub const WHOLE: [&str; 6] = [
    "tokens-lib",
    "tokens-status",
    "own-tokens-status",
    "tokens-source",
    "plugin-data",
    "options",
];

impl Pair {
    pub fn new(before: impl Into<Value>, after: impl Into<Value>) -> Self {
        Self {
            before: before.into(),
            after: after.into(),
        }
    }

    pub fn turned(&self) -> Self {
        Self::new(self.after.clone(), self.before.clone())
    }
}

impl Delta {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    pub fn components(&self) -> &[(Uuid, Pair)] {
        &self.by_id[0]
    }

    /// How many layers changed.
    pub fn layers(&self) -> usize {
        self.pages.iter().map(|page| page.layers.len()).sum()
    }

    /// How many things changed, but for the ones where only a date did.
    pub fn count(&self) -> usize {
        let Self {
            pages,
            new,
            gone,
            order,
            by_id,
            whole,
        } = self;
        let of = |pairs: &Vec<(Uuid, Pair)>| pairs.iter().filter(|(_, pair)| !quiet::is_only_a_date(pair)).count();
        let own = pages.iter().filter(|page| page.own.is_some()).count();
        let inside = pages.iter().map(|page| of(&page.layers)).chain(by_id.iter().map(of)).sum::<usize>();
        own + inside + new.len() + gone.len() + usize::from(order.is_some()) + whole.len()
    }

    pub fn whole_of(&self, name: &str) -> Option<&Pair> {
        self.whole.iter().find(|(key, _)| key.name() == name).map(|(_, pair)| pair)
    }

    /// Whether nothing changed but layers and, maybe, components.
    pub fn is_of_layers(&self) -> bool {
        let Self {
            pages,
            new,
            gone,
            order,
            by_id,
            whole,
        } = self;
        let others = new.is_empty() && gone.is_empty() && order.is_none() && whole.is_empty();
        others && by_id[1..].iter().all(Vec::is_empty) && pages.iter().all(|page| page.own.is_none())
    }
}
