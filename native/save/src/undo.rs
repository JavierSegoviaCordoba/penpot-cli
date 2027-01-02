// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Puts back what a write changed, in all its files. What somebody changed after in the same place stops it, and it says where.

use anyhow::{Context, Result, anyhow};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::model::{File, Files};
use penpot_sync_engine::value::Value;

use crate::ahead::read_ahead;
use crate::delta::Conflict;
use crate::ending::State as Ending;
use crate::files::{Downloads, FILES_AHEAD};
use crate::history::{FileEntry, FileState, History, Record};
use crate::ready::{After, Prepared, Ready, Wanted, prepare};
use crate::state::State;
use crate::write::{About, Writer, Written, left};

/// What an undo would do, made ready.
pub struct Undo {
    pub job: String,
    pub ready: Vec<Ready>,
    about: About,
}

fn nothing(why: impl Into<String>) -> anyhow::Error {
    Ending::NothingWritten.stop(why)
}

/// The one that is said or, without one, the last one that is not undone.
fn chosen(history: &History, job: Option<&str>) -> Result<Record> {
    let record = match job {
        Some(job) => history.record(job).ok_or_else(|| nothing(format!("no job {job}")))?,
        None => {
            let can = |record: &Record| record.undone.is_none() && record.undoes.is_none() && record.state == Ending::Saved;
            history
                .records()
                .into_iter()
                .rfind(can)
                .ok_or_else(|| nothing("there is nothing to undo"))?
        }
    };
    if let Some(by) = &record.undone {
        return Err(nothing(format!("\"{}\" is undone already by {by}", record.id)));
    }
    if !record.can_undo() {
        return Err(nothing(format!(
            "\"{}\" ended in {}: there is nothing to undo",
            record.id,
            record.state.word()
        )));
    }
    Ok(record)
}

fn id_of(entry: &FileEntry) -> Result<Uuid> {
    Uuid::parse(&entry.id).context("the history does not say which file it is")
}

/// What can be done when the changes are not kept any more.
fn say_versions(downloads: &Downloads, job: &str, files: &[&FileEntry]) -> Result<anyhow::Error> {
    let mut said = Vec::new();
    for entry in files {
        let versions = downloads.server.rpc("get-file-snapshots", [("file-id", id_of(entry)?.into())])?;
        let has = |version: &Value| version.get(kw::ID).as_uuid().map(|id| id.to_string()) == entry.version;
        let is_there = entry.version.is_some() && versions.items().is_some_and(|versions| versions.iter().any(has));
        said.push(match &entry.version {
            Some(version) if is_there => format!("penpot-cli restore {} {version}   ({})", entry.id, entry.name),
            _ => format!("{}: its version of before is not in Penpot either", entry.name),
        });
    }
    Ok(nothing(format!(
        "what \"{job}\" changed is not kept any more, so it cannot be undone layer by layer. A version of the whole file can come back, and what was changed after \
         it goes too:\n  {}",
        said.join("\n  ")
    )))
}

/// The marks of the plugins as Penpot keeps them, from `{"namespace": {"key": "value"}}`.
pub fn marks_of(marks: &serde_json::Map<String, serde_json::Value>) -> Value {
    let keys = |space: &serde_json::Value| {
        let keys = space.as_object().into_iter().flatten();
        let text = |value: &serde_json::Value| value.as_str().map_or(Value::Nil, Value::from);
        Value::Map(std::sync::Arc::new(keys.map(|(key, value)| (key.as_str().into(), text(value))).collect()))
    };
    Value::map(marks.iter().map(|(space, all)| (Keyword::new(&format!("shared/{space}")), keys(all))))
}

/// Works out all of it. Nothing is sent.
pub fn prepare_undo(writer: &mut Writer, downloads: &Downloads, job: Option<&str>, marks: &Value, is_dry: bool, about: About) -> Result<Undo> {
    let history = writer.history.clone();
    // One that was cut in the middle goes back whole, and is not one to undo.
    if let Some(cut) = job
        .and_then(|job| history.record(job))
        .filter(|record| record.state == Ending::Writing && !is_dry)
    {
        writer.return_cut_ones_of(&cut.files.iter().map(id_of).collect::<Result<Vec<_>>>()?)?;
    }
    let record = chosen(&history, job)?;
    let is_touched = |entry: &&FileEntry| matches!(entry.state, FileState::Saved | FileState::NotBack);
    let files: Vec<_> = record.files.iter().filter(is_touched).rev().collect();
    if files.iter().any(|entry| !history.has_delta(&record.id, entry.n)) {
        return Err(say_versions(downloads, &record.id, &files)?);
    }
    if !is_dry {
        let ids: Vec<_> = files.iter().map(|entry| id_of(entry)).collect::<Result<_>>()?;
        writer.return_cut_ones_of(&ids)?;
    }
    let (mut ready, mut conflicts) = (Vec::new(), Vec::new());
    for entry in &files {
        writer.watch(id_of(entry)?);
    }
    let open = |entry: &&FileEntry| {
        writer.server.say(&format!("looking at \"{}\"", entry.name));
        Ok((File::new(downloads.file(id_of(entry)?)?)?, history.delta(&record.id, entry.n)?))
    };
    read_ahead(&files, FILES_AHEAD, open, |entry, (file, delta)| {
        let id = file.id;
        let now = State::of(&file)?;
        let back = left(&now, &delta, Some(marks))?;
        drop(delta);
        let name = Some(entry.name.clone());
        conflicts.extend(back.conflicts.into_iter().map(|odd| Conflict { file: name.clone(), ..odd }));
        if !conflicts.is_empty() {
            return Ok(());
        }
        let wanted = Wanted {
            files: &Files::from_iter([(id, file.into())]),
            id,
            after: After::changes(&now, back.changes)?,
            what: Some("undo".into()),
            exact: true,
            guard: None,
        };
        match prepare(wanted, &writer.desk)? {
            Prepared::Ready(file) => ready.push(*file),
            Prepared::Nothing => {}
            Prepared::Problems(_) => return Err(anyhow!("an undo is not looked at by the guard")),
        }
        Ok(())
    })?;
    if !conflicts.is_empty() {
        let mut stopped = Ending::NothingWritten.stopped(format!("{} things were changed by somebody after it", conflicts.len()));
        stopped.conflicts = conflicts;
        return Err(stopped.into());
    }
    let about = About {
        name: Some(format!("undo {}", record.name)),
        undoes: Some(record.id.clone()),
        ..about
    };
    Ok(Undo {
        job: record.id,
        ready,
        about,
    })
}

impl Undo {
    pub fn write(self, writer: &mut Writer) -> Result<Written> {
        let Self { job, ready, about } = self;
        let written = writer.write_all(ready, &[], about)?;
        if matches!(written.state, Ending::Saved | Ending::NothingToChange)
            && let Some(mut record) = writer.history.record(&job)
        {
            record.undone.clone_from(&written.job);
            // One that was left in the middle is as before already, and its files can be updated again.
            if written.job.is_none() && record.state == Ending::RollbackFailed {
                record.more.insert("settled".into(), true.into());
            }
            // Without the mark, another undo of the same finds nothing to change.
            if let Err(error) = writer.history.put_record(&record) {
                writer
                    .server
                    .say(&format!("it is undone, and \"{job}\" could not be marked as undone: {error:#}"));
            }
        }
        Ok(written)
    }
}
