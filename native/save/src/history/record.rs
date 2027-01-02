// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What happened in a write. What another program wrote in it and is not known here is kept as it came.

use chrono::{SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value as Json};

use crate::ending::State;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FileState {
    #[serde(rename = "not yet")]
    NotYet,
    /// Something was sent, or is going to be at once.
    #[serde(rename = "sent")]
    Sent,
    #[serde(rename = "saved")]
    Saved,
    #[serde(rename = "as before")]
    AsBefore,
    #[serde(rename = "not back")]
    NotBack,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct FileEntry {
    pub n: usize,
    pub id: String,
    #[serde(default)]
    pub name: String,
    /// The one that it had before.
    pub revn: u64,
    /// The one that it had after.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub now: Option<u64>,
    pub state: FileState,
    /// The save point.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(flatten)]
    pub more: Map<String, Json>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Record {
    pub id: String,
    #[serde(default)]
    pub name: String,
    pub state: State,
    #[serde(default)]
    pub why: Option<String>,
    #[serde(default)]
    pub at: String,
    #[serde(default)]
    pub files: Vec<FileEntry>,
    /// The write that put this one back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub undone: Option<String>,
    /// The write that this one puts back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub undoes: Option<String>,
    #[serde(flatten)]
    pub more: Map<String, Json>,
}

impl Record {
    pub fn can_undo(&self) -> bool {
        matches!(self.state, State::Saved | State::RollbackFailed) && self.undone.is_none()
    }

    pub(super) fn to_text(&self) -> anyhow::Result<String> {
        let mut text = Vec::new();
        let format = serde_json::ser::PrettyFormatter::with_indent(b" ");
        self.serialize(&mut serde_json::Serializer::with_formatter(&mut text, format))?;
        Ok(String::from_utf8(text)?)
    }
}

/// The time as `toISOString` says it.
pub fn now_text() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true)
}
