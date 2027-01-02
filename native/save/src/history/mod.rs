// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What was written, kept on the disk as `penpot-cli` keeps it: `<id>.json` says what happened, `<id>.<n>.delta` what changed in each file, `<id>.<n>.parts` the
//! layers of each part of a save that went in parts, and `<id>.beat` is the clock of a write that goes on.

mod beat;
mod names;
mod prune;
mod record;

use std::fs;
use std::io::{BufReader, ErrorKind};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow};
use penpot_sync_engine::cljs::Uuid;
use penpot_sync_engine::transit;
use penpot_sync_engine::value::{Pool, Value};

pub use beat::Beat;
pub use record::{FileEntry, FileState, Record, now_text};

use crate::delta::Delta;
use crate::delta::part::Part;
use crate::ending::State;

#[derive(Clone, Debug)]
pub struct History {
    folder: PathBuf,
}

impl History {
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self { folder: folder.into() }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.join(name)
    }

    /// Whole or nothing: never half a file.
    fn put(&self, name: &str, text: &[u8]) -> Result<()> {
        let (new, path) = (self.path(&format!("{name}.new")), self.path(name));
        let written = fs::create_dir_all(&self.folder)
            .and_then(|()| fs::write(&new, text))
            .and_then(|()| fs::rename(&new, &path));
        written.with_context(|| format!("writing the history, {}", path.display()))
    }

    pub fn put_record(&self, record: &Record) -> Result<()> {
        self.put(&format!("{}.json", record.id), record.to_text()?.as_bytes())
    }

    /// `None` when there is none, or when it is not one.
    pub fn record(&self, id: &str) -> Option<Record> {
        let text = fs::read_to_string(self.path(&format!("{id}.json"))).ok()?;
        serde_json::from_str(&text).ok()
    }

    /// All of them, the oldest first.
    pub fn records(&self) -> Vec<Record> {
        let names = self.names();
        let mut records: Vec<Record> = names.iter().filter_map(|name| self.record(name.strip_suffix(".json")?)).collect();
        records.sort_by(|one, other| (&one.at, &one.id).cmp(&(&other.at, &other.id)));
        records
    }

    fn names(&self) -> Vec<String> {
        let entries = fs::read_dir(&self.folder).into_iter().flatten().flatten();
        entries.filter_map(|entry| entry.file_name().into_string().ok()).collect()
    }

    /// Takes a delta that was written somewhere else, and is of no use there any more.
    pub fn take_delta(&self, id: &str, n: usize, from: &Path) -> Result<()> {
        self.put(&format!("{id}.{n}.delta"), &fs::read(from).with_context(|| from.display().to_string())?)?;
        // What is left there goes away with its folder.
        let _ = fs::remove_file(from);
        Ok(())
    }

    pub fn has_delta(&self, id: &str, n: usize) -> bool {
        self.path(&format!("{id}.{n}.delta")).exists()
    }

    pub fn delta(&self, id: &str, n: usize) -> Result<Delta> {
        let file = match fs::File::open(self.path(&format!("{id}.{n}.delta"))) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                return Err(State::NothingWritten.stop(format!("what \"{id}\" changed is not kept any more: use `restore` with its version")));
            }
            Err(error) => return Err(error).context("reading the history"),
        };
        let value = transit::read_from(BufReader::new(file), &mut Pool::default());
        Delta::from_value(&value.map_err(|why| anyhow!("what \"{id}\" changed cannot be read: {why}"))?)
    }

    pub fn put_parts(&self, id: &str, n: usize, parts: &[Part]) -> Result<()> {
        let layer = |(page, layer): &(Uuid, Uuid)| Value::vector(vec![(*page).into(), (*layer).into()]);
        let parts = parts.iter().map(|part| Value::set(part.iter().map(layer).collect()));
        let text = transit::write(&Value::vector(parts.collect())).map_err(anyhow::Error::msg)?;
        self.put(&format!("{id}.{n}.parts"), text.as_bytes())
    }

    /// `None` for a save that went whole.
    pub fn parts(&self, id: &str, n: usize) -> Option<Vec<Part>> {
        let text = fs::read_to_string(self.path(&format!("{id}.{n}.parts"))).ok()?;
        let parts = transit::read(&text, &mut Pool::default()).ok()?;
        let layer = |layer: &Value| match layer.items()? {
            [page, layer] => Some((page.as_uuid()?, layer.as_uuid()?)),
            _ => None,
        };
        let part = |part: &Value| part.items()?.iter().map(layer).collect::<Option<Part>>();
        parts.items()?.iter().map(part).collect()
    }
}
