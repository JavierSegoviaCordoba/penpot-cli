// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! One file of a write: its save point, its messages, and the read back.

use anyhow::{Context, Result, bail};
use chrono::Utc;
use serde_json::json;

use super::Writer;
use super::give_back::Answer;
use super::send::Refused;
use crate::history::{FileEntry, FileState, Record};
use crate::ready::Ready;
use crate::server::Row;

/// In the history, what the server said of the save of a file: one without it may still be on its way.
pub(super) const ANSWER: &str = "answer";
pub(super) const TAKEN: &str = "taken";
pub(super) const REFUSED: &str = "refused";

impl Writer<'_> {
    fn mark(&self, record: &mut Record, at: usize, change: impl FnOnce(&mut FileEntry)) -> Result<()> {
        change(&mut record.files[at]);
        self.history.put_record(record)
    }

    fn save_point(&self, file: &Ready) -> Result<String> {
        let what = file.what.as_ref().map(|what| format!("{what} ")).unwrap_or_default();
        let label = format!("before penpot-cli {what}{}", Utc::now().format("%Y-%m-%dT%H:%M"));
        Ok(self.server.make_version(file.id, &label)?.to_string())
    }

    pub(super) fn write_one(&mut self, record: &mut Record, at: usize, file: &Ready, is_last: bool) -> Result<()> {
        let n = at + 1;
        let version = self.save_point(file)?;
        self.mark(record, at, |entry| {
            entry.state = FileState::Sent;
            entry.version = Some(version);
        })?;
        self.hooks.die("die-before-write", n);
        let sent = self.send_all(file, n, |writer, part| {
            writer.mark(record, at, |entry| drop(entry.more.insert("part".into(), part.into())))
        });
        self.hooks.die("die-after-write", n);
        self.hooks.break_down("break-after-write", n);
        self.hooks.wait("wait-after-write", n);
        let answer = match &sent {
            Ok(sent) if sent.answer == Answer::Taken => Some(TAKEN),
            Ok(sent) => (sent.answer == Answer::Refused).then_some(REFUSED),
            Err(error) => error.is::<Refused>().then_some(REFUSED),
        };
        if let Some(answer) = answer {
            self.mark(record, at, |entry| drop(entry.more.insert(ANSWER.into(), answer.into())))?;
        }
        let sent = sent?;
        let began = self.server.clock.now();
        // Without an answer the server is asked what it has; nothing is sent twice.
        let row: Option<Row> = self.server.patient(|| self.server.row(file.project, file.id)).ok().flatten();
        let row = row.context("the server does not answer")?;
        let has_others = sent.others || row.revn() > file.revn + file.messages.len() as u64;
        self.read_back(file, &record.id, n, has_others)?;
        let seconds = self.server.clock.since(began).as_secs_f64();
        if !sent.hears && !is_last {
            bail!("after its save the server does not say who has a file open any more");
        }
        let notes = [
            file.whole
                .as_ref()
                .map(|why| format!("it could not be cut ({why}) and went whole, as the page sends it")),
            has_others.then(|| "somebody else saved the same file at the same time; both changes are there".to_owned()),
            (!sent.hears)
                .then(|| "after this save the server does not say who has a file open: nothing more can be written until it does".to_owned()),
        ];
        let notes: Vec<_> = notes.into_iter().flatten().collect();
        self.mark(record, at, |entry| {
            entry.state = FileState::Saved;
            entry.now = Some(row.revn());
            entry.more.insert("read-back".into(), json!(seconds));
            entry.more.insert("mb".into(), json!(file.mb()));
            entry.more.insert("parts".into(), json!(sent.sent));
            if !notes.is_empty() {
                entry.more.insert("note".into(), notes.join("; ").into());
            }
        })
    }
}
