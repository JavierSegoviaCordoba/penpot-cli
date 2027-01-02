// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The libraries that the files of a write have taken, marked once all is saved.

use anyhow::{Context, Result};
use penpot_sync_engine::cljs::{Uuid, kw};
use rustc_hash::FxHashMap;

use super::Writer;
use crate::history::{FileEntry, Record};

/// A library that a file has taken.
#[derive(Clone, Copy, Debug)]
pub struct Taken {
    pub file: Uuid,
    pub library: Uuid,
    pub read: Option<ReadAs>,
}

/// The library that was read, to know whether it is that one still.
#[derive(Clone, Copy, Debug)]
pub struct ReadAs {
    pub project: Uuid,
    pub revn: u64,
}

/// In the history, of a write that began to mark: Penpot has no way to take a mark back.
const MARKED: &str = "marked";
/// And when what it marked went back, so that the next update offers it again.
const BACK: &str = "back";

fn note(entry: &mut FileEntry, text: &str) {
    let before = entry.more.get("note").and_then(|note| note.as_str());
    let all = before.map_or_else(|| text.to_owned(), |before| format!("{before}; {text}"));
    entry.more.insert("note".into(), all.into());
}

/// It went back after its marks.
pub(super) fn went_back(record: &mut Record, now: String) {
    if record.more.contains_key(MARKED) {
        record.more.insert(BACK.into(), now.into());
    }
}

impl Writer<'_> {
    /// The name of a library that somebody saved after it was read. `revn`: the one that it has to have.
    fn changed_since(&self, library: Uuid, read: ReadAs, revn: u64) -> Result<Option<String>> {
        let row = self.server.patient(|| self.server.row(read.project, library))?;
        let row = row.context("it is not there any more")?;
        Ok((row.revn() != revn).then(|| row.0.get(kw::NAME).as_text().unwrap_or_default().to_owned()))
    }

    /// The mark has the time of the server, now, and not the one of what was read. So a library that somebody saved meanwhile is not marked, and the next
    /// update offers it again. `ours`: the number that each file of this write has after it.
    pub(super) fn mark_taken(&self, taken: &[Taken], ours: &FxHashMap<Uuid, u64>, mut record: Option<&mut Record>) -> Result<()> {
        if let Some(record) = record.as_deref_mut().filter(|_| !taken.is_empty()) {
            record.more.insert(MARKED.into(), true.into());
            self.history.put_record(record)?;
        }
        let mut by_library: Vec<(Uuid, Vec<&Taken>)> = Vec::new();
        for one in taken {
            match by_library.iter_mut().find(|(library, _)| *library == one.library) {
                Some((_, its)) => its.push(one),
                None => by_library.push((one.library, vec![one])),
            }
        }
        for (library, its) in by_library {
            let read = its.iter().find_map(|one| one.read);
            let revn = ours.get(&library).copied().or(read.map(|read| read.revn));
            if let Some((read, revn)) = read.zip(revn)
                && let Some(name) = self.changed_since(library, read, revn)?
            {
                let text = format!("somebody saved the library \"{name}\" meanwhile: the next `update` takes that too");
                self.server.say(&text);
                for entry in record.iter_mut().flat_map(|record| &mut record.files) {
                    if its.iter().any(|one| one.file.to_string() == entry.id) {
                        note(entry, &text);
                    }
                }
                continue;
            }
            for one in its {
                let params = [("file-id", one.file.into()), ("library-id", library.into())];
                self.server.rpc("update-file-library-sync-status", params)?;
            }
        }
        Ok(())
    }
}
