// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Takes away what the older writes changed. What happened stays written.

use std::fs;

use rustc_hash::{FxHashMap, FxHashSet};

use super::{History, Record};
use crate::ending::State;

/// How many writes of each file, and of all, keep what they changed.
const MOST: usize = 60;

/// The writes whose changes stay: the last ones of each file, so the writes in one file never take the undo of another, and the last ones of all.
fn kept(records: &[Record]) -> FxHashSet<&str> {
    let last = &records[records.len().saturating_sub(MOST)..];
    let mut kept: FxHashSet<&str> = last.iter().map(|record| record.id.as_str()).collect();
    let mut seen: FxHashMap<&str, usize> = FxHashMap::default();
    for record in records.iter().rev() {
        let files: FxHashSet<&str> = record.files.iter().map(|file| file.id.as_str()).collect();
        let is_recent = || files.iter().any(|file| seen.get(file).copied().unwrap_or_default() < MOST);
        if record.state == State::Writing || (record.can_undo() && is_recent()) {
            kept.insert(&record.id);
            if record.can_undo() {
                files.iter().for_each(|file| *seen.entry(file).or_default() += 1);
            }
        }
    }
    kept
}

/// The write that a file of changes is of.
fn write_of(name: &str) -> Option<&str> {
    let name = name.strip_suffix(".delta").or_else(|| name.strip_suffix(".parts"))?;
    let (id, n) = name.rsplit_once('.')?;
    (!n.is_empty() && n.bytes().all(|digit| digit.is_ascii_digit())).then_some(id)
}

impl History {
    /// Gives the writes that could be undone until now, to say it. It never fails: what somebody else has open is left for the next write.
    pub fn prune(&self) -> Vec<String> {
        let records = self.records();
        let stay = kept(&records);
        let known: FxHashMap<&str, &Record> = records.iter().map(|record| (record.id.as_str(), record)).collect();
        let mut dropped = Vec::new();
        for name in self.names() {
            let Some(record) = write_of(&name).filter(|id| !stay.contains(id)).and_then(|id| known.get(id)) else {
                continue;
            };
            let gone = fs::remove_file(self.path(&name)).is_ok();
            if gone && name.ends_with(".delta") && record.can_undo() && !dropped.contains(&record.id) {
                dropped.push(record.id.clone());
            }
        }
        dropped
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_of_the_changes() {
        assert_eq!(write_of("1224-235901-till.2.delta"), Some("1224-235901-till"));
        assert_eq!(write_of("1224-235901-till.12.parts"), Some("1224-235901-till"));
        assert_eq!(write_of("1224-235901-till.json"), None);
        assert_eq!(write_of("a.delta"), None);
    }
}
