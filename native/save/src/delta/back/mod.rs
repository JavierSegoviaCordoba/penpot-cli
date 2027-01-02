// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The changes that put back in a file what a write changed: `back` of `penpot-cli.history`. What somebody else changed in the same place is a
//! conflict, and what they changed anywhere else stays.

mod components;
mod conflict;
mod layer;
mod list;
mod page;
mod page_own;
mod plugin_data;
mod whole;

use anyhow::Result;
use penpot_sync_engine::cljs::{Keyword, kw};
use penpot_sync_engine::value::Value;

pub use conflict::{Conflict, names as conflict_names};

use super::Delta;
use crate::same::{FAR, same};
use crate::state::State;

/// What the file is like now.
#[derive(Clone, Copy, Debug)]
pub enum How<'a> {
    /// Just as the write left it: each layer ends as it was to the last decimal.
    Exact,
    /// Somebody may have changed it after. The marks are keys of plugins that only say that something changed: they are never a conflict, and take
    /// the value that is said here, by namespace and key.
    Shared { marks: Option<&'a Value> },
}

#[derive(Clone, Debug, Default)]
pub struct Back {
    pub changes: Vec<Value>,
    pub conflicts: Vec<Conflict>,
}

fn key(name: &str) -> Keyword {
    Keyword::new(name)
}

/// A change, with what it says.
fn change(kind: &str, entries: impl IntoIterator<Item = (Keyword, Value)>) -> Value {
    Value::map(std::iter::once((kw::TYPE, key(kind).into())).chain(entries))
}

impl Delta {
    pub fn back(&self, now: &State, how: How) -> Result<Back> {
        let mut back = Back::default();
        for (id, page) in &self.gone {
            let there = now.page(*id).is_some();
            anyhow::ensure!(!there, "a page that a write took away is there again");
            back.changes.push(change("add-page", [(kw::PAGE, page.clone())]));
        }
        for page in &self.pages {
            match now.page(page.id) {
                Some(there) => page::back(there, page, how, &mut back)?,
                None => back.conflicts.push(Conflict::of_page(&page.name, "somebody deleted the page after")),
            }
        }
        self.conflicts_of_entries(now, &mut back.conflicts);
        for (id, page) in &self.new {
            if let Some(there) = now.page(*id)
                && !same(&there.to_value().get(kw::OBJECTS), &page.get(kw::OBJECTS), FAR)
            {
                let name = page.get(kw::NAME);
                back.conflicts
                    .push(Conflict::of_page(&name, "it is a new page and somebody changed it after"));
            }
        }
        self.back_plugin_data(now, how, &mut back);
        self.back_components(now, &mut back.changes);
        self.back_entries(now, &mut back.changes);
        self.back_tokens(now, &mut back)?;
        for (id, _) in &self.new {
            if now.page(*id).is_some() {
                back.changes.push(change("del-page", [(kw::ID, (*id).into())]));
            }
        }
        // A file that has its pages as they were does not need it.
        let order = self.order.iter().filter(|order| order.before != *now.data(kw::PAGES));
        let order = order.flat_map(|order| order.before.items().unwrap_or_default());
        for (at, page) in order.enumerate() {
            back.changes
                .push(change("mov-page", [(kw::ID, page.clone()), (kw::INDEX, (at as f64).into())]));
        }
        Ok(back)
    }
}
