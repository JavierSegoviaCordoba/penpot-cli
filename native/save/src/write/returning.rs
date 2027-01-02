// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! All the files of a write that were touched go back, the last one first.

use anyhow::{Context, Result, ensure};
use penpot_sync_engine::cljs::Uuid;

use super::give_back::{Gone, Touched};
use super::{Writer, not_known};
use crate::caught::caught;
use crate::ending::State;
use crate::history::{FileEntry, FileState, Record};

/// What a record has of a file, to say it.
struct End {
    at: usize,
    name: String,
    gone: Gone,
}

fn touched(entry: &FileEntry) -> Result<Touched> {
    Ok(Touched {
        id: Uuid::parse(&entry.id).context("the history does not say which file it is")?,
        n: entry.n,
        revn: entry.revn,
        version: entry.version.as_deref().and_then(Uuid::parse),
        is_unseen: matches!(entry.state, FileState::Sent),
    })
}

fn last_word(ends: &[End], record: &Record, why: &str) -> (State, String) {
    let failed = ends.iter().filter_map(|end| match &end.gone {
        Gone::Failed(why) => {
            let version = record.files[end.at].version.as_deref().unwrap_or("none");
            Some(format!("{} ({why}), version {version}", end.name))
        }
        _ => None,
    });
    let failed: Vec<_> = failed.collect();
    if !failed.is_empty() {
        return (State::RollbackFailed, format!("{why}. Could not put back: {}", failed.join("; ")));
    }
    if ends.iter().all(|end| matches!(end.gone, Gone::NeverChanged)) {
        return (State::NothingWritten, why.to_owned());
    }
    let names: Vec<_> = ends.iter().map(|end| end.name.as_str()).collect();
    (State::RolledBack, format!("{why}. As it was before: {}", names.join(", ")))
}

impl Writer<'_> {
    fn return_one(&mut self, job: &str, entry: &FileEntry) -> Result<Gone> {
        let delta = self.history.delta(job, entry.n)?;
        let parts = self.history.parts(job, entry.n);
        self.give_back(&touched(entry)?, &delta, parts.as_deref())
    }

    /// Gives the record with its last word.
    pub(super) fn return_all(&mut self, mut record: Record, why: &str) -> Result<Record> {
        // Putting it back counts more than saying that it goes on.
        let _clock = self.history.start_clock(&record.id).ok();
        let mut ends = Vec::new();
        for at in (0..record.files.len()).rev() {
            let entry = &record.files[at];
            if !matches!(entry.state, FileState::Sent | FileState::Saved) {
                continue;
            }
            self.server.say(&format!("putting \"{}\" back", entry.name));
            // After one that waited all its time, the others do not wait for a server that is down still.
            let has_failed = ends.iter().any(|end: &End| matches!(end.gone, Gone::Failed(_)));
            let gone = caught(|| {
                ensure!(!has_failed || self.server.is_there(), "the server does not answer");
                self.return_one(&record.id, entry)
            })
            .unwrap_or_else(|error| Gone::Failed(format!("{error:#}")));
            let name = entry.name.clone();
            ends.push(End { at, name, gone });
        }
        for end in &ends {
            let is_back = !matches!(end.gone, Gone::Failed(_));
            record.files[end.at].state = if is_back { FileState::AsBefore } else { FileState::NotBack };
        }
        let (state, why) = last_word(&ends, &record, why);
        record.state = state;
        record.why = Some(why);
        // It stays as WRITING, without a clock: the next write looks at it again.
        let kept = self.history.put_record(&record);
        kept.map_err(|error| {
            let why = record.why.take().unwrap_or_default();
            not_known(
                record.id.clone(),
                format!("it ended in {} ({why}), and the history could not say it: {error:#}", state.word()),
            )
        })?;
        Ok(record)
    }

    /// The writes that did not end: the program was killed, or the computer.
    pub(super) fn cut_ones(&self) -> Vec<Record> {
        let is_cut = |record: &Record| record.state == State::Writing && !self.history.is_going_on(&record.id);
        self.history.records().into_iter().filter(is_cut).collect()
    }

    /// Puts all of them back. Says what it did.
    pub fn finish(&mut self) -> Result<Vec<Record>> {
        let cut = self.cut_ones().into_iter();
        cut.map(|record| self.return_all(record, "the program was stopped while it wrote"))
            .collect()
    }
}
