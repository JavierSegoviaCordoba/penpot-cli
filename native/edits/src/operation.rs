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
    Token { set: String, name: String, value: String },
    Set(Set),
}

impl<W: Watch> Session<'_, W> {
    pub fn run(&mut self, operation: &Operation) -> Result<()> {
        match operation {
            Operation::Token { set, name, value } => self.token(set, name, value)?,
            Operation::Set(set) => self.set(set)?,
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
}
