// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Puts one file as it was before a write. What somebody else changed after, in other places, stays.

use anyhow::Result;
use penpot_sync_engine::cljs::{Keyword, Uuid};

use super::late::numbers;
use super::{Left, Writer, left};
use crate::delta::Delta;
use crate::delta::part::Part;
use crate::server::{Failed, Put};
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
    pub answer: Answer,
}

/// What is known of the last message that was sent.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Answer {
    /// The server took it.
    Taken,
    /// The server said that it did not take it, or it was not sent: it cannot arrive any more. It may be there all the same, as a server can fail once it is done.
    Refused,
    /// Nobody knows: it may still be on its way.
    Unknown,
}

pub(super) enum Gone {
    Back {
        /// Something had been written.
        had_changed: bool,
        /// It was saved more times than ours: somebody else did it, and it stays.
        has_others: bool,
    },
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
        let ours = |now: &State| parts.map_or(1, |parts| delta.parts_there(now, parts) as u64);
        let (mut now, mut todo) = self.look(file, delta)?;
        // How many saves came since the file was read, and how many of them are ours.
        let mut came = revn(&now).saturating_sub(file.revn);
        let mut sent = ours(&now);
        let mut is_alone = revn(&now) == file.revn + sent;
        // The one message that went is there.
        let mut is_over = file.answer != Answer::Unknown || (parts.is_none() && !todo.is_nothing());
        if parts.is_some()
            && is_alone
            && !todo.is_nothing()
            && todo.conflicts.is_empty()
            && let Some(version) = file.version
        {
            let put = self.put_version(file, &now, version, numbers(&now))?;
            (now, todo) = self.look(file, delta)?;
            if let Put::Saved(count) = put {
                (came, sent, is_alone) = (came + count, ours(&now), false);
            }
            is_over |= put != Put::Not;
        }
        if !is_over {
            came += self.close_the_way(file, now)?;
            (now, todo) = self.look(file, delta)?;
            (sent, is_alone) = (sent.max(ours(&now)), false);
        }
        let has_others = match file.answer {
            // Of one that was taken, all its messages went.
            Answer::Taken => came > parts.map_or(1, |parts| parts.len() as u64),
            _ if todo.is_nothing() && parts.is_none() => came > 0,
            _ => came > sent,
        };
        if todo.is_nothing() {
            let had_changed = file.answer == Answer::Taken || (parts.is_some() && sent > 0);
            return Ok(Gone::Back { had_changed, has_others });
        }
        let gone = self.finish_back(file, delta, (now, todo), is_alone)?;
        Ok(match gone {
            Gone::Back { has_others: more, .. } => Gone::Back {
                had_changed: true,
                has_others: has_others || more,
            },
            failed @ Gone::Failed(_) => failed,
        })
    }

    /// `is_alone`: every save since the version was ours.
    fn finish_back(&mut self, file: &Touched, delta: &Delta, (now, todo): (State, Left), is_alone: bool) -> Result<Gone> {
        if !todo.conflicts.is_empty() {
            return Ok(Gone::Failed(say_conflicts(&todo)));
        }
        let (taken, error) = self.send_back(file, &now, &todo)?;
        let (after, mut todo) = self.look(file, delta)?;
        let mut has_others = revn(&after) > revn(&now) + taken;
        let is_alone = is_alone && revn(&after) == revn(&now) + taken;
        let version = file.version.filter(|_| !todo.is_nothing());
        if let Some(version) = version.filter(|_| is_alone) {
            has_others = matches!(self.put_version(file, &after, version, numbers(&after))?, Put::Saved(_));
            todo = self.look(file, delta)?.1;
        }
        if todo.is_nothing() {
            return Ok(Gone::Back {
                had_changed: true,
                has_others,
            });
        }
        let why = error.map(|error| format!(": {error}")).unwrap_or_default();
        let others = if version.is_some() && !(is_alone && !has_others) {
            "; there are saves after it that may be of somebody else, so its version of before was not put over them"
        } else {
            ""
        };
        Ok(Gone::Failed(format!("{} changes could not go back{why}{others}", todo.count)))
    }
}
