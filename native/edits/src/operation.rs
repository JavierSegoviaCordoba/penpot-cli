// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The operations that somebody can ask for, as the program reads them: `ops.js` of penpot-cli.

use anyhow::{Result, bail};
use penpot_sync_engine::cljs::{Keyword, kw};
use serde::Deserialize;

use crate::asked::{New, Own, Set, tidy_set};
use crate::gridding::Where;
use crate::linking::Link;
use crate::ordering::At;
use crate::pathing::Path;
use crate::plugin_data::PluginData;
use crate::property::Property;
use crate::session::Session;
use crate::tracking::{Cell, Track, tidy_cell};
use crate::watch::Watch;

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "op", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Operation {
    Token {
        set: String,
        name: String,
        value: String,
        /// Only of a new one.
        r#type: Option<String>,
        description: Option<String>,
    },
    Set(#[serde(deserialize_with = "tidy_set")] Box<Set>),
    Text(Box<New<Text>>),
    Board(Box<New<Plain>>),
    Rectangle(Box<New<Plain>>),
    Ellipse(Box<New<Plain>>),
    Path(Path),
    Copy(Box<New<Copy>>),
    /// A board that lays out what it has inside.
    Layout {
        id: String,
        r#type: String,
        layout: Option<serde_json::Map<String, serde_json::Value>>,
    },
    /// A layer in another board, or in another place of its own.
    Move {
        id: String,
        to: Option<String>,
        index: Option<usize>,
        /// The cell of a grid, from 1.
        row: Option<usize>,
        column: Option<usize>,
    },
    Track(Track),
    #[serde(deserialize_with = "tidy_cell")]
    Cell(Cell),
    Remove {
        id: Option<String>,
        #[serde(default)]
        ids: Vec<String>,
    },
    /// All the layers of a board in another order, or a layer in another place of its own.
    Order {
        id: String,
        children: Option<Vec<String>>,
        index: Option<usize>,
        at: Option<At>,
    },
    /// A layer again, over itself.
    Duplicate {
        id: String,
        #[serde(rename = "as")]
        as_name: Option<String>,
    },
    AddVariant(AddVariant),
    /// A board that is a component from now on.
    Component {
        id: Option<String>,
        #[serde(default)]
        ids: Vec<String>,
        #[serde(rename = "as")]
        as_name: Option<String>,
        name: Option<String>,
    },
    /// A component that is a variant, with another one beside it.
    ToVariants {
        component: String,
        #[serde(rename = "as")]
        as_name: Option<String>,
    },
    /// Several components that are the variants of one.
    Combine {
        components: Vec<String>,
        #[serde(rename = "as")]
        as_name: Option<String>,
    },
    Property(Property),
    Link(Link),
    PluginData(PluginData),
}

impl Operation {
    /// The layers that it says by their id or their name.
    pub(crate) fn layers(&self) -> Vec<&String> {
        match self {
            Self::Token { .. } => Vec::new(),
            Self::Set(set) => vec![&set.id],
            Self::Text(new) => new.place.as_name.iter().collect(),
            Self::Board(new) | Self::Rectangle(new) | Self::Ellipse(new) => new.place.as_name.iter().collect(),
            Self::Path(Path::New(new)) => new.place.as_name.iter().collect(),
            Self::Path(Path::Again(again)) => vec![&again.id],
            Self::Copy(new) => new.place.as_name.iter().collect(),
            Self::Layout { id, .. } | Self::Move { id, .. } => vec![id],
            Self::Track(Track { id, .. }) | Self::Cell(Cell { id, .. }) => vec![id],
            Self::Remove { id, ids } => id.iter().chain(ids).collect(),
            Self::Order { id, .. } => vec![id],
            Self::Duplicate { id, as_name } => std::iter::once(id).chain(as_name).collect(),
            Self::AddVariant(variant) => variant.id.iter().chain(&variant.as_name).collect(),
            Self::Component { id, ids, .. } => id.iter().chain(ids).collect(),
            Self::ToVariants { as_name, .. } | Self::Combine { as_name, .. } => as_name.iter().collect(),
            Self::Property(property) => property.id.iter().collect(),
            Self::Link(link) => vec![&link.id],
            Self::PluginData(data) => data.id.iter().collect(),
        }
    }

    /// The tokens that it gives to its layers.
    pub(crate) fn tokens(&self) -> impl Iterator<Item = (&String, &serde_json::Value)> {
        let tokens = match self {
            Self::Set(set) => Some(&set.tokens),
            Self::Text(new) => Some(&new.set.tokens),
            Self::Board(new) | Self::Rectangle(new) | Self::Ellipse(new) => Some(&new.set.tokens),
            Self::Path(Path::New(new)) => Some(&new.set.tokens),
            Self::Copy(new) => Some(&new.set.tokens),
            _ => None,
        };
        tokens.into_iter().flatten()
    }
}

impl<W: Watch> Session<'_, W> {
    pub fn run(&mut self, operation: &Operation) -> Result<()> {
        match operation {
            Operation::Token {
                set,
                name,
                value,
                r#type,
                description,
            } => self.token(set, name, value, r#type.as_deref(), description.as_deref())?,
            Operation::Set(set) => self.set(set)?,
            Operation::Text(new) => self.text(new)?,
            Operation::Board(new) => self.draw(kw::FRAME, new)?,
            Operation::Rectangle(new) => self.draw(Keyword::new("rect"), new)?,
            Operation::Ellipse(new) => self.draw(Keyword::new("circle"), new)?,
            Operation::Path(path) => self.path(path)?,
            Operation::Copy(new) => self.copy(new)?,
            Operation::Layout { id, r#type, layout } => self.add_layout(id, r#type, layout.as_ref())?,
            Operation::Move { id, to, index, row, column } => self.move_to(id, to.as_deref(), Where::new(*index, *row, *column)?)?,
            Operation::Track(track) => self.track(track)?,
            Operation::Cell(cell) => self.cell(cell)?,
            Operation::Remove { ids, .. } if !ids.is_empty() => self.remove(ids)?,
            Operation::Remove { id, .. } => self.remove(id.as_slice())?,
            Operation::Order { id, children, index, at } => self.put_in_order(id, children.as_deref(), *index, *at)?,
            Operation::Duplicate { id, as_name } => self.duplicate_layer(id, as_name.as_deref())?,
            Operation::AddVariant(variant) => self.add_variant(variant)?,
            Operation::Component { id, ids, as_name, name } => {
                let [layer] = ids.iter().chain(id).collect::<Vec<_>>()[..] else {
                    bail!("a component of several layers is not done yet: put them in a board first");
                };
                self.add_component(layer, as_name.as_deref(), name.as_deref())?;
            }
            Operation::ToVariants { component, as_name } => self.make_variants(component, as_name.as_deref())?,
            Operation::Combine { components, as_name } => self.combine(components, as_name.as_deref())?,
            Operation::Property(property) => self.property(property)?,
            Operation::Link(link) => self.link(link)?,
            Operation::PluginData(data) => self.plugin_data(data)?,
        }
        self.settle()
    }
}

/// What a layer gets. The rest of what Penpot can set is not done yet, and serde says so.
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
pub struct Text {
    pub text: String,
}

impl Own for Text {
    const KEYS: &[&str] = &["text"];
}

/// A board, a rectangle or an ellipse.
#[derive(Clone, Debug, Deserialize)]
pub struct Plain {}

impl Own for Plain {
    const KEYS: &[&str] = &[];
}

/// A copy of a component, by its id, its name or the name that an operation gave it.
#[derive(Clone, Debug, Deserialize)]
pub struct Copy {
    pub component: String,
    /// Its name or its id.
    pub library: Option<String>,
    #[serde(default)]
    pub props: serde_json::Map<String, serde_json::Value>,
}

impl Own for Copy {
    const KEYS: &[&str] = &["component", "library", "props"];
}
