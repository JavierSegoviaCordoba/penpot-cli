// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Is every copy equal to its component? What it has of its own is listed layer by layer: declared content (texts, chosen pieces and variants, seen
//! or hidden, width or fill of the copy, links, names) is only counted; anything else is a fault of the file.

mod against;
mod around;
mod as_component;
mod drawings;
mod fault;
mod gap;
mod looks;
mod numbers;
mod own_content;
mod scales;
mod seen;
mod tokens;
mod walk;

use penpot_sync_engine::cljs::{Keyword, Uuid};
use penpot_sync_engine::refused::Result;
use penpot_sync_engine::value::{Map, Value};
use rustc_hash::{FxHashMap, FxHashSet};

pub use fault::{Copy, Fault, Own};
pub use tokens::{Paint, Tokens};

use crate::design::Design;
use crate::marks::Rules;

/// The attributes that the job gave to each layer.
pub type Declared = FxHashMap<Uuid, FxHashSet<Keyword>>;

#[derive(Debug, Default)]
pub struct Report {
    pub copies: usize,
    pub layers: usize,
    /// How many of each kind of content that a copy may have of its own.
    pub content: Map,
    pub faults: Vec<Fault>,
}

impl Report {
    fn count(&mut self, content: Keyword) {
        let counted = self.content.get(content).as_number().unwrap_or(0.0);
        self.content.set(content, counted + 1.0);
    }

    /// As the program in ClojureScript has it.
    pub fn to_value(&self) -> Value {
        Value::map([
            (Keyword::new("copies"), (self.copies as f64).into()),
            (Keyword::new("layers"), (self.layers as f64).into()),
            (Keyword::new("content"), Value::Map(self.content.clone().into())),
            (Keyword::new("faults"), Value::vector(self.faults.iter().map(Fault::to_value).collect())),
        ])
    }
}

/// What is looked at, and what the faults of it are known by.
#[derive(Clone, Copy)]
pub struct Look<'a> {
    pub design: &'a Design<'a>,
    /// Without them, or without the fonts, the letters cannot be compared and are not looked at.
    pub tokens: &'a Tokens,
    pub declared: &'a Declared,
    pub rules: &'a Rules,
}

pub fn faults(look: Look) -> Result<Report> {
    let mut report = Report::default();
    for page in look.design.pages() {
        let seen = seen::Seen::new(look, &page);
        walk::page(&seen, &mut report)?;
        drawings::look(&seen, &mut report)?;
        scales::look(&seen, &mut report);
    }
    Ok(report)
}
