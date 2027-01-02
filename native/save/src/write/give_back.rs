// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Puts one file as it was before a write. What somebody else changed after, in other places, stays.

use anyhow::Result;
use penpot_sync_engine::cljs::{Keyword, Uuid};

use super::late::vern;
use super::{Left, Writer, left};
use crate::delta::Delta;
use crate::delta::part::Part;
use crate::server::Failed;
use crate::state::State;

/// Said of the ones that changed the same.
const SAID: usize = 3;
const REVN: &str = "revn";

/// The file of the history that goes back.
pub(super) struct Touched {
    pub id: Uuid,
    pub n: usize,
    pub revn: u64,
    pub version: Option<Uuid>,
    /// Its save was sent and nobody saw it there.
    pub is_unseen: bool,
}

pub(super) enum Gone {
    /// Nothing had been written.
    NeverChanged,
    Back,
    Failed(String),
}

pub(super) fn revn(file: &State) -> u64 {
    file.number(Keyword::new(REVN))
}

fn say_conflicts(left: &Left) -> String {
    let say = left.conflicts.iter().take(SAID).map(|odd| format!("{}, {}", odd.name, odd.what));
    format!("somebody changed the same after us: {}", say.collect::<Vec<_>>().join("; "))
}

impl Writer<'_> {
    pub(super) fn look(&self, file: &Touched, delta: &Delta) -> Result<(State, Left)> {
        let now = self.file_now(file.id)?;
        let left = left(&now, delta, None)?;
        Ok((now, left))
    }

    /// The whole version of before, one small message. What it says is of no use: the file is read after it.
    pub(super) fn restore(&self, file: &Touched, version: Uuid) {
        let params = [("file-id", file.id.into()), ("id", version.into())];
        let _ = self.server.rpc("restore-file-snapshot", params);
    }

    /// Sends what is left. Gives how many messages the server took, and why it did not take the next one.
    fn send_back(&mut self, file: &Touched, now: &State, left: &Left) -> Result<(u64, Option<Failed>)> {
        let messages = self.cut_back(now, &left.changes)?;
        for (at, message) in messages.iter().enumerate() {
            let sent = self.server.update(&message.path);
            message.drop();
            self.presence.hears(file.id, 3);
            if let Err(error) = sent {
                return Ok((at as u64, Some(error)));
            }
        }
        Ok((messages.len() as u64, None))
    }

    /// What went in parts goes back with its version, whole on the server, and so does what the server does not take back. The version of before also takes
    /// away what came after it, so it is only for when every save since then is ours, one for each message that is there. With one more, or one that nobody
    /// can say whose it is, it stays as it is and that is said.
    pub(super) fn give_back(&mut self, file: &Touched, delta: &Delta, parts: Option<&[Part]>) -> Result<Gone> {
        self.hooks.die("die-while-return", file.n);
        self.hooks.break_down("break-while-return", file.n);
        let (mut now, mut todo) = self.look(file, delta)?;
        if file.is_unseen && todo.is_nothing() && revn(&now) == file.revn {
            let seen = self.close_the_way(file, delta, vern(&now))?;
            if seen.1.is_nothing() && revn(&seen.0) == file.revn + 1 {
                return Ok(Gone::NeverChanged);
            }
            (now, todo) = seen;
        }
        // One message is there whole, or there is nothing to put back.
        let sent = parts.map_or(1, |parts| delta.parts_there(&now, parts) as u64);
        let is_alone = revn(&now) == file.revn + sent;
        if parts.is_some()
            && is_alone
            && todo.count > 0
            && todo.conflicts.is_empty()
            && let Some(version) = file.version
        {
            self.restore(file, version);
            let seen = revn(&now);
            (now, todo) = self.look(file, delta)?;
            return self.finish_back(file, delta, (now, todo), is_alone.then_some(seen));
        }
        let seen = revn(&now);
        self.finish_back(file, delta, (now, todo), is_alone.then_some(seen))
    }

    /// `seen`: its number when every save since the version was ours.
    fn finish_back(&mut self, file: &Touched, delta: &Delta, (now, todo): (State, Left), seen: Option<u64>) -> Result<Gone> {
        if todo.is_nothing() {
            return Ok(if revn(&now) == file.revn { Gone::NeverChanged } else { Gone::Back });
        }
        if !todo.conflicts.is_empty() {
            return Ok(Gone::Failed(say_conflicts(&todo)));
        }
        let (taken, error) = self.send_back(file, &now, &todo)?;
        let (after, mut todo) = self.look(file, delta)?;
        let is_alone = seen == Some(revn(&now)) && revn(&after) == revn(&now) + taken;
        let version = file.version.filter(|_| !todo.is_nothing());
        if let Some(version) = version.filter(|_| is_alone) {
            self.restore(file, version);
            todo = self.look(file, delta)?.1;
        }
        if todo.is_nothing() {
            return Ok(Gone::Back);
        }
        let why = error.map(|error| format!(": {error}")).unwrap_or_default();
        let others = if version.is_some() && !is_alone {
            "; there are saves after it that may be of somebody else, so its version of before was not put over them"
        } else {
            ""
        };
        Ok(Gone::Failed(format!("{} changes could not go back{why}{others}", todo.count)))
    }
}
