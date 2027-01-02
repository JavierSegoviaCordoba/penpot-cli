// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! How a command ends, in one word, and the error that stops one.

use std::fmt;

use penpot_checks::guard::Problem;
use serde::{Deserialize, Serialize};

use crate::delta::Conflict;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum State {
    /// It goes on, or it was cut in the middle.
    #[serde(rename = "WRITING")]
    Writing,
    #[serde(rename = "SAVED")]
    Saved,
    #[serde(rename = "NOTHING TO CHANGE")]
    NothingToChange,
    #[serde(rename = "DRY RUN")]
    DryRun,
    #[serde(rename = "NOTHING WRITTEN")]
    NothingWritten,
    #[serde(rename = "ROLLED BACK")]
    RolledBack,
    #[serde(rename = "ROLLBACK FAILED")]
    RollbackFailed,
    /// It failed with something sent, and nobody can say how it is.
    #[serde(rename = "NOT KNOWN")]
    NotKnown,
}

/// Why a command stopped, with how everything is left.
#[derive(Debug)]
pub struct Stopped {
    pub state: State,
    pub why: String,
    /// The write of the history.
    pub job: Option<String>,
    /// What the guard found.
    pub problems: Vec<Problem>,
    /// What somebody else changed.
    pub conflicts: Vec<Conflict>,
}

impl State {
    pub fn word(self) -> String {
        serde_json::to_value(self)
            .ok()
            .and_then(|word| Some(word.as_str()?.to_owned()))
            .unwrap_or_default()
    }

    pub fn stopped(self, why: impl Into<String>) -> Stopped {
        Stopped {
            state: self,
            why: why.into(),
            job: None,
            problems: Vec::new(),
            conflicts: Vec::new(),
        }
    }

    pub fn stop(self, why: impl Into<String>) -> anyhow::Error {
        self.stopped(why).into()
    }
}

impl fmt::Display for Stopped {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.why)
    }
}

impl std::error::Error for Stopped {}
