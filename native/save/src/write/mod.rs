// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Writes one file or several as one thing: what fails takes back the ones that were written already.

mod checks;
mod closing;
mod give_back;
mod late;
mod left;
mod one;
mod read_back;
mod returning;
mod send;
mod together;

use anyhow::{Result, anyhow};
use penpot_sync_engine::cljs::{Uuid, random_id};
use penpot_sync_engine::value::Value;
use serde::Serialize;
use serde_json::{Map, Value as Json};

pub use left::{Left, left};

use crate::caught::caught;
use crate::ending::{State, Stopped};
use crate::history::{FileEntry, FileState, History, Record, now_text};
use crate::hooks::Hooks;
use crate::message::Desk;
use crate::presence::Presence;
use crate::ready::Ready;
use crate::server::Server;
use crate::workspace::Workspace;

/// A library that a file has taken, marked once all is saved.
#[derive(Clone, Copy, Debug)]
pub struct Taken {
    pub file: Uuid,
    pub library: Uuid,
}

/// What the history has to know of a write.
#[derive(Clone, Debug, Default)]
pub struct About {
    pub name: Option<String>,
    /// The id, when who asks has one already.
    pub id: Option<String>,
    pub undoes: Option<String>,
    pub more: Map<String, Json>,
}

/// A file that was saved, for the answer.
#[derive(Clone, Debug, Serialize)]
pub struct Saved {
    pub id: String,
    pub name: String,
    pub revn: Option<u64>,
    pub version: Option<String>,
    #[serde(flatten)]
    pub more: Map<String, Json>,
}

#[derive(Clone, Debug)]
pub struct Written {
    pub state: State,
    pub job: Option<String>,
    /// The writes that could be undone until now.
    pub dropped: Vec<String>,
    pub written: Vec<Saved>,
}

pub struct Writer<'a> {
    pub server: &'a Server,
    pub history: History,
    pub desk: Desk,
    presence: Presence<'a>,
    hooks: Hooks,
}

/// As `{:type :mod-page :id "no"}`: the server cannot take it.
fn wrong_change() -> Value {
    use penpot_sync_engine::cljs::{Keyword, kw};
    Value::map([(kw::TYPE, Keyword::new("mod-page").into()), (kw::ID, "no".into())])
}

/// It ended with something sent, and its record could not be written.
fn not_known(job: String, why: String) -> anyhow::Error {
    Stopped {
        job: Some(job),
        ..State::NotKnown.stopped(why)
    }
    .into()
}

impl<'a> Writer<'a> {
    /// `ours`: the connections of the program that uses this one, that are nobody.
    pub fn new(server: &'a Server, history: History, workspace: Workspace, ours: impl IntoIterator<Item = Uuid>) -> Self {
        let session = random_id();
        Self {
            server,
            history,
            desk: Desk::new(workspace, session),
            presence: Presence::new(server, ours.into_iter().chain([session])),
            hooks: Hooks::from_environment(),
        }
    }

    /// Looks already at who opens a file, while it is made ready.
    pub fn watch(&mut self, file: Uuid) {
        self.presence.watch(file);
    }

    fn record(&self, ready: &[Ready], about: About) -> Record {
        let name = about.name.or_else(|| ready.iter().find_map(|file| file.what.clone()));
        let name = name.unwrap_or_else(|| "change".into());
        let file = |(at, file): (usize, &Ready)| FileEntry {
            n: at + 1,
            id: file.id.to_string(),
            name: file.name.clone(),
            revn: file.revn,
            now: None,
            state: FileState::NotYet,
            version: None,
            more: Map::from_iter([("layers".to_owned(), file.layers.into())]),
        };
        Record {
            id: about.id.unwrap_or_else(|| self.history.new_id(&name, chrono::Local::now())),
            name,
            state: State::Writing,
            why: None,
            at: now_text(),
            files: ready.iter().enumerate().map(file).collect(),
            undone: None,
            undoes: about.undoes,
            more: about.more,
        }
    }

    /// All were looked at by the guard already. They go in their order, one at a time: a library before the files that use it.
    pub fn write_all(&mut self, ready: Vec<Ready>, taken: &[Taken], about: About) -> Result<Written> {
        if ready.is_empty() {
            self.mark_taken(taken)?;
            return Ok(Written {
                state: State::NothingToChange,
                job: None,
                dropped: Vec::new(),
                written: Vec::new(),
            });
        }
        self.return_cut_ones(&ready)?;
        self.check_all(&ready)?;
        let mut record = self.record(&ready, about);
        for (at, file) in ready.iter().enumerate() {
            self.history.take_delta(&record.id, at + 1, &file.delta)?;
            if !file.parts.is_empty() {
                self.history.put_parts(&record.id, at + 1, &file.parts)?;
            }
        }
        let clock = self.history.start_clock(&record.id)?;
        self.history.put_record(&record)?;
        let began = std::time::Instant::now();
        let small: Vec<_> = ready.iter().map(|file| file.what.is_none() && file.touched < 9).collect();
        if let Err(why) = caught(|| self.write_files(&mut record, ready, taken)) {
            return Err(self.end_back(record, &format!("{why:#}")));
        }
        let id = record.id.clone();
        let written = caught(|| self.close(record, &small, began.elapsed()));
        drop(clock);
        // Its record stays as WRITING: the next write puts it back.
        written.map_err(|error| not_known(id, format!("it is saved, and the history could not say it: {error:#}")))
    }

    fn write_files(&mut self, record: &mut Record, ready: Vec<Ready>, taken: &[Taken]) -> Result<()> {
        let total = ready.len();
        for (at, file) in ready.into_iter().enumerate() {
            self.server.say(&format!("saving \"{}\", {} of {total}", file.name, at + 1));
            caught(|| self.write_one(record, at, &file, at + 1 == total)).map_err(|why| anyhow!("{}: {why:#}", file.name))?;
            self.presence.let_go(file.id);
        }
        self.mark_taken(taken)
            .map_err(|error| anyhow!("the library could not be marked as taken: {error:#}"))
    }

    fn mark_taken(&self, taken: &[Taken]) -> Result<()> {
        for Taken { file, library } in taken {
            let params = [("file-id", (*file).into()), ("library-id", (*library).into())];
            self.server.rpc("update-file-library-sync-status", params)?;
        }
        Ok(())
    }

    /// Puts all of it back, and gives how it ended.
    fn end_back(&mut self, record: Record, why: &str) -> anyhow::Error {
        let id = record.id.clone();
        let ended = caught(|| self.return_all(record, why)).map_err(|error| {
            // One that says how it ended is enough.
            if error.is::<Stopped>() {
                error
            } else {
                not_known(id, format!("{why}, and going back failed: {error:#}"))
            }
        });
        match ended {
            Ok(record) => Stopped {
                job: Some(record.id),
                ..record.state.stopped(record.why.unwrap_or_default())
            }
            .into(),
            Err(error) => error.context(why.to_owned()),
        }
    }
}
