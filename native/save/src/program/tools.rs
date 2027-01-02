// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What every command has.

use std::io::Write as _;

use anyhow::Result;
use penpot_sync_engine::cljs::Uuid;
use serde_json::{Value as Json, json};

use crate::files::{Cache, Downloads};
use crate::history::History;
use crate::hooks::Hooks;
use crate::server::{Account, Clock, Server};
use crate::workspace::Workspace;
use crate::write::Writer;

pub struct Tools {
    pub server: Server,
    /// For the files that are read. The writer has its own.
    workspace: Workspace,
}

/// One that reads no more is not a reason to leave a write in the middle.
pub fn print(line: &Json) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{line}").and_then(|()| out.flush());
}

impl Tools {
    pub fn open() -> Result<Self> {
        let hooks = Hooks::from_environment();
        let clock = if hooks.is_hurried() {
            Clock::hurried()
        } else if hooks.is_quick() {
            Clock::quick()
        } else {
            Clock::real()
        };
        let say = |text: &str| print(&json!({ "step": text }));
        Ok(Self {
            server: Server::new(Account::from_environment()?, clock, Box::new(say))?,
            workspace: Workspace::open()?,
        })
    }

    pub fn downloads(&self) -> Downloads<'_> {
        Downloads {
            server: &self.server,
            cache: Cache::from_environment(),
            workspace: &self.workspace,
        }
    }

    pub fn fresh(&self, word: &str) -> std::path::PathBuf {
        self.workspace.fresh(word)
    }

    pub fn writer(&self, ours: impl IntoIterator<Item = Uuid>) -> Result<Writer<'_>> {
        let folder = std::env::var_os("PENPOT_CLI_HISTORY").filter(|folder| !folder.is_empty());
        let history = History::new(folder.unwrap_or_else(|| "history".into()));
        Ok(Writer::new(&self.server, history, Workspace::open()?, ours))
    }
}
