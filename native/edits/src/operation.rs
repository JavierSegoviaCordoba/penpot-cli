// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The operations that somebody can ask for, as the program reads them: `ops.js` of penpot-cli.

use anyhow::Result;
use serde::Deserialize;

use crate::session::Session;
use crate::watch::Watch;

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "op", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Operation {
    Token {
        set: String,
        name: String,
        value: String,
    },
    Set(Set),
    Text(Box<Text>),
    Remove {
        id: Option<String>,
        #[serde(default)]
        ids: Vec<String>,
    },
    /// All the layers of a board, in another order.
    Order {
        id: String,
        children: Vec<String>,
    },
    AddVariant(AddVariant),
}

impl Operation {
    /// The layers that it says by their id or their name.
    pub(crate) fn layers(&self) -> Vec<&String> {
        match self {
            Self::Token { .. } => Vec::new(),
            Self::Set(set) => vec![&set.id],
            Self::Text(text) => text.as_name.iter().collect(),
            Self::Remove { id, ids } => id.iter().chain(ids).collect(),
            Self::Order { id, .. } => vec![id],
            Self::AddVariant(variant) => variant.id.iter().chain(&variant.as_name).collect(),
        }
    }

    /// The tokens that it gives to its layers.
    pub(crate) fn tokens(&self) -> impl Iterator<Item = (&String, &serde_json::Value)> {
        let tokens = match self {
            Self::Set(set) => Some(&set.tokens),
            Self::Text(text) => Some(&text.tokens),
            _ => None,
        };
        tokens.into_iter().flatten()
    }
}

impl<W: Watch> Session<'_, W> {
    pub fn run(&mut self, operation: &Operation) -> Result<()> {
        match operation {
            Operation::Token { set, name, value } => self.token(set, name, value)?,
            Operation::Set(set) => self.set(set)?,
            Operation::Text(text) => self.text(text)?,
            Operation::Remove { ids, .. } if !ids.is_empty() => self.remove(ids)?,
            Operation::Remove { id, .. } => self.remove(id.as_slice())?,
            Operation::Order { id, children } => self.order(id, children)?,
            Operation::AddVariant(variant) => self.add_variant(variant)?,
        }
        self.settle()
    }
}

/// What a layer gets. The rest of what Penpot can set is not done yet, and serde says so.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Set {
    pub id: String,
    /// The name of each token, and the attributes that it gives: one, or a list.
    #[serde(default)]
    pub tokens: serde_json::Map<String, serde_json::Value>,
    pub name: Option<String>,
    pub hidden: Option<bool>,
    /// As Penpot keeps it: `layout-item-h-sizing` and the others.
    pub layout: Option<serde_json::Map<String, serde_json::Value>>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    /// The place in the page, and in the board where it is.
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub parent_x: Option<f64>,
    pub parent_y: Option<f64>,
}

impl Set {
    pub(crate) fn has_place(&self) -> bool {
        [self.x, self.y, self.parent_x, self.parent_y].iter().any(Option::is_some)
    }

    pub(crate) fn says_nothing(&self) -> bool {
        let sizes = self.width.or(self.height).is_some() || self.has_place();
        self.tokens.is_empty() && self.name.is_none() && self.hidden.is_none() && self.layout.is_none() && !sizes
    }
}

/// One more variant, as the one that is said, by its component or by a layer of it.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddVariant {
    pub component: Option<String>,
    pub id: Option<String>,
    /// What is not as in the first one.
    pub props: Option<serde_json::Map<String, serde_json::Value>>,
    #[serde(rename = "as")]
    pub as_name: Option<String>,
}

/// A new text. Without `to` it goes to the page.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Text {
    pub text: String,
    pub to: Option<String>,
    pub page: Option<String>,
    /// The place among the layers of the board, from the first one of the list that a person sees.
    pub index: Option<usize>,
    /// The name for the operations that come after it.
    #[serde(rename = "as")]
    pub as_name: Option<String>,
    pub name: Option<String>,
    pub grow_type: Option<String>,
    pub font_family: Option<String>,
    pub font_weight: Option<serde_json::Value>,
    pub font_style: Option<String>,
    pub font_size: Option<serde_json::Value>,
    #[serde(default)]
    pub tokens: serde_json::Map<String, serde_json::Value>,
}
