// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The tokens of a file put back, each thing of them whole.

use anyhow::Result;
use penpot_sync_engine::cljs::kw;
use penpot_sync_engine::value::Value;

use super::{Back, Conflict, change, key};
use crate::delta::Delta;
use crate::same::{FAR, same};
use crate::state::State;

const NAMES: [&str; 4] = ["tokens-lib", "tokens-source", "own-tokens-status", "tokens-status"];

/// The sets and the themes that are on, as a change says them.
fn on(status: &Value) -> [(penpot_sync_engine::cljs::Keyword, Value); 2] {
    let active = match status {
        Value::Tagged(tagged) => tagged.1.clone(),
        other => other.clone(),
    };
    let ids = |name| match active.get(key(name)) {
        Value::Nil => Value::set(Vec::new()),
        ids => ids,
    };
    [(key("theme-ids"), ids("active-theme-ids")), (key("set-ids"), ids("active-set-ids"))]
}

impl Delta {
    pub(super) fn back_tokens(&self, now: &State, back: &mut Back) -> Result<()> {
        for name in NAMES {
            let Some(pair) = self.whole_of(name) else { continue };
            let there = now.data(key(name));
            if same(there, &pair.before, FAR) {
                continue;
            }
            if !same(there, &pair.after, FAR) {
                back.conflicts.push(Conflict::new(name.into(), "somebody changed the tokens after"));
                continue;
            }
            let before = pair.before.clone();
            back.changes.push(match name {
                "tokens-lib" => change("set-tokens-lib", [(key("tokens-lib"), before)]),
                "tokens-source" => change("set-tokens-source", [(kw::FILE_ID, now.id()?.into()), (key("library-id"), before)]),
                "own-tokens-status" => change("set-own-tokens-status", on(&before)),
                _ => change("set-tokens-status", on(&before)),
            });
        }
        if self.whole_of("options").is_some() {
            back.conflicts.push(Conflict::of_file("its options cannot go back by themselves"));
        }
        Ok(())
    }
}
