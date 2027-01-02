// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The messages of one file, one after another. Without an answer the server is asked what it has; nothing is sent twice.

use std::fmt;

use anyhow::Result;
use penpot_sync_engine::cljs::{Keyword, Uuid};
use penpot_sync_engine::value::Value;
use serde::Serialize;

use super::give_back::Answer;
use super::{Writer, wrong_change};
use crate::message::Message;
use crate::ready::Ready;
use crate::server::Failed;

const HEARS: usize = 20;
/// After one that is as big as a save can be.
const HEARS_LATE: usize = 120;
const MOST_SAID: usize = 300;

/// What was measured of a message.
#[derive(Clone, Debug, Serialize)]
pub struct Sent {
    pub mb: f64,
    /// Until it answered.
    pub seconds: f64,
    /// Until it heard again.
    pub hears: f64,
}

pub(super) struct SentAll {
    /// Whether the server still says who has the file open.
    pub hears: bool,
    /// Whether somebody else saved meanwhile, as the server says it.
    pub others: bool,
    /// What it said of them. After an error, the save that is seen there may be of somebody else.
    pub answer: Answer,
    pub sent: Vec<Sent>,
}

/// The last message was not sent, or the server said no: nothing is on its way.
#[derive(Debug)]
pub(super) struct Refused(String);

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Refused {}

/// Whether the answer of a save has saves of somebody else.
fn has_others(answer: &Value, session: Uuid) -> bool {
    let lagged = answer.get(Keyword::new("lagged"));
    let is_other = |save: &Value| save.get(Keyword::new("session-id")).as_uuid() != Some(session);
    lagged.items().is_some_and(|saves| saves.iter().any(is_other))
}

impl Writer<'_> {
    /// Sends one and waits until the server hears again.
    pub(super) fn hears_after(&mut self, file: Uuid, message: &Message) -> bool {
        let tries = if message.bytes > self.desk.most { HEARS_LATE } else { HEARS };
        self.presence.hears(file, tries)
    }

    fn give(&self, file: &Ready, n: usize, part: usize) -> Result<Value, Failed> {
        let (message, place) = (&file.messages[part], format!("{n}.{}", part + 1));
        self.hooks.die_soon("die-while-write", n);
        self.hooks.die_soon("die-while-part", &place);
        let is_refused = self.hooks.has("refuse-part", &place) || (part == 0 && self.hooks.has("refuse", n));
        let answer = if is_refused {
            self.give_wrong(file, part)
        } else {
            self.server.update(&message.path)
        };
        let is_lost = self.hooks.has("lose-answer", n) || self.hooks.has("lose-part", &place);
        if is_lost && answer.is_ok() {
            return Err(Failed::silent("the answer was lost"));
        }
        answer
    }

    /// Only for the proofs: one that the server does not take.
    fn give_wrong(&self, file: &Ready, part: usize) -> Result<Value, Failed> {
        let numbers = [
            ("id", file.id.into()),
            ("revn", ((file.revn + part as u64) as f64).into()),
            ("vern", (file.vern as f64).into()),
        ];
        let said = [("session-id", self.desk.session.into()), ("changes", Value::vector(vec![wrong_change()]))];
        let message = Value::map(numbers.into_iter().chain(said).map(|(key, value)| (Keyword::new(key), value)));
        let path = self.desk.workspace.fresh("wrong");
        crate::server::write(&message, &path).map_err(|why| Failed::silent(why.to_string()))?;
        self.server.update(&path)
    }

    /// Before each one but the first, nobody may have the file open.
    pub(super) fn send_all(&mut self, file: &Ready, n: usize, mut each: impl FnMut(&Self, String) -> Result<()>) -> Result<SentAll> {
        let total = file.messages.len();
        let mut all = SentAll {
            hears: true,
            others: false,
            answer: Answer::Taken,
            sent: Vec::new(),
        };
        for (part, message) in file.messages.iter().enumerate() {
            let place = format!("{n}.{}", part + 1);
            let say = |why: String| {
                if total > 1 {
                    format!("part {} of {total}: {why}", part + 1)
                } else {
                    why
                }
            };
            // With a message of before that nobody answered, something may still be on its way.
            let refused = |why: String, answer: Answer| match answer {
                Answer::Unknown => anyhow::anyhow!(say(why)),
                _ => anyhow::Error::new(Refused(say(why))),
            };
            if !all.hears {
                return Err(refused(
                    "after the part before, the server does not say who has a file open any more".into(),
                    all.answer,
                ));
            }
            if part > 0 {
                self.presence
                    .check_free(file.id, &file.name)
                    .map_err(|why| refused(why.to_string(), all.answer))?;
            }
            self.hooks.die("die-before-part", &place);
            let began = self.server.clock.now();
            let answer = self.give(file, n, part);
            let seconds = self.server.clock.since(began).as_secs_f64();
            self.hooks.die("die-after-part", &place);
            self.hooks.wait("wait-after-part", &place);
            match answer {
                Ok(answer) => all.others |= has_others(&answer, self.desk.session),
                Err(error) => {
                    let revn = file.revn + part as u64;
                    let row = self.server.row_after(file.project, file.id, revn, &error);
                    let row = row.ok_or_else(|| anyhow::anyhow!(say("the server does not answer".into())))?;
                    all.answer = if !error.is_answer() || all.answer == Answer::Unknown {
                        Answer::Unknown
                    } else {
                        Answer::Refused
                    };
                    if row.revn() == revn {
                        let why: String = error.to_string().chars().take(MOST_SAID).collect();
                        let why = format!("the server did not take it: {why}");
                        return Err(refused(why, all.answer));
                    }
                }
            }
            if total > 1 {
                each(self, format!("{} of {total}", part + 1))?;
            }
            let heard = self.server.clock.now();
            all.hears = self.hears_after(file.id, message);
            let hears = self.server.clock.since(heard).as_secs_f64();
            message.drop();
            all.sent.push(Sent {
                mb: message.mb(),
                seconds,
                hears,
            });
        }
        Ok(all)
    }
}
