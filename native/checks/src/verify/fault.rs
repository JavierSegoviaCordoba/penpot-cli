// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Something that is not as it has to be.

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::value::Value;

#[derive(Clone, Debug)]
pub struct Copy {
    pub id: Uuid,
    pub name: Value,
}

/// Of a layer of a copy.
#[derive(Clone, Debug)]
pub struct Own {
    pub copy: Copy,
    /// What its component says. `None`: it is not a thing of that kind, and a nil is that its component has nothing.
    pub want: Option<Value>,
    /// What the layer has to take to be as its component says, {attribute of the layer: value}; nil when it is not one plain value.
    pub take: Option<Value>,
}

#[derive(Clone, Debug)]
pub struct Fault {
    pub attribute: Keyword,
    pub layer: Uuid,
    pub page: Value,
    pub board: Value,
    /// The name of the layer or, in a copy, its path.
    pub name: Value,
    pub what: String,
    /// `None`: its value is not the one of its token.
    pub own: Option<Own>,
}

impl Fault {
    /// As the program in ClojureScript has it.
    pub fn to_value(&self) -> Value {
        let kind = if self.own.is_some() { "own" } else { "value" };
        let mut entries = vec![
            (Keyword::new("kind"), Keyword::new(kind).into()),
            (kw::ATTR, self.attribute.into()),
            (kw::ID, self.layer.to_string().as_str().into()),
            (kw::PAGE, self.page.clone()),
            (Keyword::new("board"), self.board.clone()),
            (kw::NAME, self.name.clone()),
            (Keyword::new("what"), self.what.as_str().into()),
        ];
        if let Some(own) = &self.own {
            entries.push((Keyword::new("copy"), own.copy.name.clone()));
            entries.push((Keyword::new("copy-id"), own.copy.id.to_string().as_str().into()));
            entries.extend(own.want.clone().map(|want| (Keyword::new("want"), want)));
            entries.extend(own.take.clone().map(|take| (Keyword::new("take"), take)));
        }
        Value::map(entries)
    }
}
