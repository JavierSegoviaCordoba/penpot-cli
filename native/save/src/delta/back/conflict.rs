// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Something that somebody else changed after a write, in the same place.

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::value::Value;
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Conflict {
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub name: String,
    pub what: String,
    /// The name of the file, when there are several.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
}

fn text(value: &Value) -> String {
    value.as_text().unwrap_or_default().to_owned()
}

/// Names one after another.
pub fn names(keys: &[Keyword]) -> String {
    keys.iter().map(|key| key.name()).collect::<Vec<_>>().join(", ")
}

impl Conflict {
    pub fn new(name: String, what: impl Into<String>) -> Self {
        Self {
            kind: "others",
            page: None,
            id: None,
            name,
            what: what.into(),
            file: None,
        }
    }

    pub fn of_file(what: impl Into<String>) -> Self {
        Self::new("file".into(), what)
    }

    pub fn of_page(name: &Value, what: &str) -> Self {
        Self {
            page: Some(text(name)),
            ..Self::new(text(name), what)
        }
    }

    /// `thing`: a layer, a component, a colour or a typography.
    pub fn of(id: Uuid, thing: &Value, what: impl Into<String>) -> Self {
        Self {
            id: Some(id.to_string()),
            ..Self::new(text(&thing.get(kw::NAME)), what)
        }
    }

    pub fn in_page(self, page: &Value) -> Self {
        Self {
            page: Some(text(page)),
            ..self
        }
    }
}
