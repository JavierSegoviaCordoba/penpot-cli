// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A value of JavaScript, of the kinds that a token has. An object that is in two places is two objects here: nothing that Penpot takes from a token changes
//! with that, as only the tokens that never end to be worked out (and have an error) would see it.

use super::number;

#[derive(Clone, Debug, PartialEq)]
pub enum Js {
    Null,
    Bool(bool),
    Number(f64),
    Text(String),
    List(Vec<Js>),
    Object(Vec<(String, Js)>),
}

impl Js {
    pub fn as_text(&self) -> Option<&str> {
        if let Self::Text(text) = self { Some(text) } else { None }
    }

    /// As `${value}` gives it.
    pub fn to_text(&self) -> String {
        match self {
            Self::Null => "null".into(),
            Self::Bool(b) => b.to_string(),
            Self::Number(n) => number::to_text(*n),
            Self::Text(text) => text.clone(),
            Self::List(items) => items
                .iter()
                .map(|item| if *item == Self::Null { String::new() } else { item.to_text() })
                .collect::<Vec<_>>()
                .join(","),
            Self::Object(_) => "[object Object]".into(),
        }
    }
}

impl From<&str> for Js {
    fn from(text: &str) -> Self {
        Self::Text(text.into())
    }
}
