// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A file of a save made ready before anything is sent: looked at by the guard, with its messages and what it changes on the disk, and nothing of it in
//! memory but how it has to end, in numbers.

mod guarded;
mod messages;

use std::path::PathBuf;

use anyhow::{Result, bail, ensure};
use chrono::Utc;
use penpot_checks::guard::Problem;
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::model::{File, Files};
use penpot_sync_engine::value::Value;
use rustc_hash::FxHashSet;

pub use guarded::Guard;

use crate::delta::part::Part;
use crate::delta::{Delta, not_said};
use crate::ending::State as Ending;
use crate::expected::Expected;
use crate::message::{Desk, Message};
use crate::server;
use crate::state::State;

/// How a file has to end.
pub struct After {
    pub state: State,
    /// The changes that make it, when they are known: they are sent when the short ones are not enough.
    pub changes: Option<Vec<Value>>,
}

impl After {
    pub fn file(state: State) -> Self {
        Self { state, changes: None }
    }

    pub fn changes(before: &State, changes: Vec<Value>) -> Result<Self> {
        let mut state = before.clone();
        state.apply(&changes, Utc::now().timestamp_millis())?;
        Ok(Self {
            state,
            changes: Some(changes),
        })
    }
}

pub struct Wanted<'a> {
    /// The file as it was read, and everything that it uses as it would be.
    pub files: &'a Files,
    pub id: Uuid,
    pub after: After,
    /// What is done, for the name of the save point. Nothing for a small change.
    pub what: Option<String>,
    /// Also the last decimals are wanted: an undo.
    pub exact: bool,
    /// `None` only for what puts back what there was.
    pub guard: Option<Guard<'a>>,
}

/// One that has something to send.
pub struct Ready {
    pub id: Uuid,
    pub project: Uuid,
    pub name: String,
    pub revn: u64,
    pub vern: u64,
    pub what: Option<String>,
    /// How many layers change.
    pub layers: usize,
    /// How many things the changes name.
    pub touched: usize,
    pub messages: Vec<Message>,
    /// The layers of each message, when there are several.
    pub parts: Vec<Part>,
    /// Why it goes whole when it is too big.
    pub whole: Option<String>,
    /// What it changes, as the history keeps it.
    pub delta: PathBuf,
    pub expected: Expected,
    /// The pages where something changes, when nothing changes anywhere else.
    pub only_pages: Option<Vec<Uuid>>,
}

pub enum Prepared {
    Nothing,
    Problems(Vec<Problem>),
    Ready(Box<Ready>),
}

/// The changes that are sent: only how each layer ends. The work may say the same layer many times, and Penpot gives all of it to every page that has the file
/// open. When that is not enough, all that was given.
fn sent(before: &State, after: &State, delta: &Delta, given: Option<Vec<Value>>, now: i64) -> Result<Vec<Value>> {
    let changes = delta.forward(before)?;
    let mut ends = before.clone();
    let made = ends.apply(&changes, now);
    if made.is_ok() && Delta::between(&ends, after).is_exact() {
        return Ok(changes);
    }
    match given {
        Some(given) => Ok(given),
        None => bail!(Ending::NothingWritten.stopped(format!(
            "the changes of \"{}\" cannot be said one by one: {}",
            before.name(),
            made.err().map_or_else(|| "they would not leave the same file".into(), |why| why.to_string())
        ))),
    }
}

pub fn prepare(wanted: Wanted, desk: &Desk) -> Result<Prepared> {
    let Wanted {
        files,
        id,
        after,
        what,
        exact,
        guard,
    } = wanted;
    let file: &File = files.get(&id).ok_or_else(|| anyhow::anyhow!("the file to write is not given"))?;
    let before = State::of(file)?;
    let now = Utc::now().timestamp_millis();
    let After {
        state: after,
        changes: given,
    } = after;
    let odd = not_said(&before, &after);
    if !odd.is_empty() {
        let odd: Vec<_> = odd.iter().map(|key| key.name()).collect();
        bail!(Ending::NothingWritten.stopped(format!(
            "\"{}\" would change something that could not be undone: {}",
            before.name(),
            odd.join(", ")
        )));
    }
    if let Some(guard) = guard {
        let problems = guard.problems(files, file, &after)?;
        if !problems.is_empty() {
            return Ok(Prepared::Problems(problems));
        }
    }
    let delta = Delta::between(&before, &after);
    if given.as_ref().is_some_and(Vec::is_empty) || if exact { delta.is_exact() } else { delta.is_nothing() } {
        return Ok(Prepared::Nothing);
    }
    let changes = sent(&before, &after, &delta, given, now)?;
    let cut = messages::cut(&before, &after, &changes, desk, desk.is_never_cut)?;
    let at = desk.workspace.fresh("delta");
    server::write(&delta.to_value(), &at)?;
    let touched: FxHashSet<Uuid> = changes.iter().filter_map(|change| change.get(kw::ID).as_uuid()).collect();
    let project = before.file.get(Keyword::new("project-id")).as_uuid();
    ensure!(project.is_some(), "the file \"{}\" does not say its project", before.name());
    Ok(Prepared::Ready(Box::new(Ready {
        id,
        project: project.unwrap_or(id),
        name: before.name().to_owned(),
        revn: before.number(Keyword::new("revn")),
        vern: before.number(Keyword::new("vern")),
        what,
        layers: delta.layers(),
        touched: touched.len(),
        messages: cut.messages,
        parts: cut.parts,
        whole: cut.whole,
        delta: at,
        expected: Expected::of(&after),
        only_pages: (delta.is_of_layers() && delta.components().is_empty()).then(|| delta.pages.iter().map(|page| page.id).collect()),
    })))
}

impl Ready {
    pub fn mb(&self) -> f64 {
        self.messages.iter().map(Message::mb).sum()
    }
}
