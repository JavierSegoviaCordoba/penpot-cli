// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Something that nobody asked for.

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::value::Value;

use super::Kind;

#[derive(Clone, Debug)]
pub struct Problem {
    pub kind: Kind,
    pub layer: Uuid,
    pub page: Value,
    pub name: Value,
    pub what: String,
    /// The names of a layer that went away and of the ones around it.
    pub inside: Vec<String>,
    /// The words that went away.
    pub gone: Option<String>,
}

impl Problem {
    /// As the program in ClojureScript has it.
    pub fn to_value(&self) -> Value {
        let mut entries = vec![
            (Keyword::new("kind"), Keyword::new(self.kind.name()).into()),
            (kw::ID, self.layer.to_string().as_str().into()),
            (kw::PAGE, self.page.clone()),
            (kw::NAME, self.name.clone()),
            (Keyword::new("what"), self.what.as_str().into()),
        ];
        if self.kind == Kind::Layers && self.what.starts_with("the layer goes away") {
            entries.push((
                Keyword::new("in"),
                Value::set(self.inside.iter().map(|name| name.as_str().into()).collect()),
            ));
        }
        entries.extend(self.gone.as_deref().map(|gone| (Keyword::new("gone"), gone.into())));
        Value::map(entries)
    }
}
