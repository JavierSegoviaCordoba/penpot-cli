// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The end of a write that is saved and read back.

use std::time::Duration;

use anyhow::Result;
use chrono::{DateTime, TimeDelta, Utc};
use penpot_sync_engine::cljs::Uuid;
use serde_json::json;

use super::{Saved, Writer, Written};
use crate::ending::State;
use crate::history::{FileEntry, Record};

/// For this long, a small change does not need a version of its own.
const RECENT: TimeDelta = TimeDelta::minutes(30);

fn saved(entry: &FileEntry) -> Saved {
    let more = entry
        .more
        .iter()
        .filter(|(key, _)| matches!(key.as_str(), "read-back" | "mb" | "parts" | "note"));
    Saved {
        id: entry.id.clone(),
        name: entry.name.clone(),
        revn: entry.now,
        version: entry.version.clone(),
        more: more.map(|(key, value)| (key.clone(), value.clone())).collect(),
    }
}

impl Writer<'_> {
    /// Whether another write of the last half hour has left a version of this file.
    fn has_recent_version(&self, records: &[Record], file: &str) -> bool {
        let is_recent = |at: &str| DateTime::parse_from_rfc3339(at).is_ok_and(|at| Utc::now().signed_duration_since(at) < RECENT);
        let has_it = |record: &Record| record.files.iter().any(|entry| entry.id == file && entry.version.is_some());
        records
            .iter()
            .any(|record| record.state == State::Saved && is_recent(&record.at) && has_it(record))
    }

    /// The version of a small change is let go when there is another one of the last half hour; its history stays, and nobody is given its id.
    pub(super) fn close(&self, mut record: Record, small: &[bool], took: Duration) -> Result<Written> {
        let records = self.history.records();
        let mut spare = Vec::new();
        for (entry, _) in record.files.iter_mut().zip(small).filter(|(_, small)| **small) {
            if self.has_recent_version(&records, &entry.id) {
                spare.extend(Uuid::parse(&entry.id).zip(entry.version.take().as_deref().and_then(Uuid::parse)));
            }
        }
        record.state = State::Saved;
        record.more.insert("seconds".into(), json!(took.as_secs_f64()));
        self.history.put_record(&record)?;
        for (file, version) in spare {
            // One that stays does no harm.
            let _ = self
                .server
                .rpc("delete-file-snapshot", [("file-id", file.into()), ("id", version.into())]);
        }
        Ok(Written {
            state: State::Saved,
            dropped: self.history.prune(),
            written: record.files.iter().map(saved).collect(),
            job: Some(record.id),
        })
    }
}
