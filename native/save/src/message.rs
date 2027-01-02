// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What is sent to the server for a save: one file, its revision, and a list of changes.

use std::path::PathBuf;

use anyhow::Result;
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::value::Value;

use crate::hooks::Hooks;
use crate::server;
use crate::state::State;
use crate::workspace::Workspace;

/// Where a save is cut, and never a reason to refuse one: what cannot be cut goes whole, as the page sends it. Penpot takes a body of 350 MiB, but it sends
/// every save through its Valkey to each page that has the file open, and Valkey cuts off at once a listener with more than 32 MB waiting: this is that with
/// a margin. `PENPOT_CLI_MB` changes it.
const MOST_MB: f64 = 24.0;
pub const MB: f64 = 1e6;

/// A message that waits on the disk.
#[derive(Debug)]
pub struct Message {
    pub path: PathBuf,
    pub bytes: u64,
}

/// Who writes: the session of this run, and where its messages wait.
pub struct Desk {
    pub session: Uuid,
    pub workspace: Workspace,
    /// The bytes where a save is cut.
    pub most: u64,
    /// Only for the proofs.
    pub is_never_cut: bool,
}

fn from_environment(name: &str) -> Option<f64> {
    std::env::var(name).ok()?.trim().parse().ok().filter(|number| *number > 0.0)
}

impl Desk {
    pub fn new(workspace: Workspace, session: Uuid) -> Self {
        let most = from_environment("PENPOT_CLI_MB").unwrap_or(MOST_MB) * MB;
        Self {
            session,
            workspace,
            most: most as u64,
            is_never_cut: Hooks::from_environment().has("no-cut", 1),
        }
    }

    /// `after`: how many messages go before it.
    pub fn message(&self, file: &State, after: u64, changes: &[Value]) -> Result<Message> {
        let [revn, vern] = ["revn", "vern"].map(Keyword::new);
        let message = Value::map([
            (kw::ID, file.id()?.into()),
            (Keyword::new("session-id"), self.session.into()),
            (revn, ((file.number(revn) + after) as f64).into()),
            (vern, file.file.get(vern).clone()),
            (Keyword::new("changes"), Value::vector(changes.to_vec())),
        ]);
        let path = self.workspace.fresh("message");
        let bytes = server::write(&message, &path)?;
        Ok(Message { path, bytes })
    }
}

impl Message {
    pub fn mb(&self) -> f64 {
        self.bytes as f64 / MB
    }

    /// Once it is sent nobody reads it again.
    pub fn drop(&self) {
        let _ = std::fs::remove_file(&self.path);
    }
}
