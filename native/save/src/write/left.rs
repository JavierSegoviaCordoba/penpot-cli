// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What is still to do for a file to be as it was before a write, to the last decimal.

use anyhow::Result;
use chrono::Utc;
use penpot_sync_engine::value::Value;

use crate::delta::{Conflict, Delta, How};
use crate::state::State;

pub struct Left {
    /// Empty when it is as it was, but for the dates.
    pub changes: Vec<Value>,
    /// How many things they change.
    pub count: usize,
    pub conflicts: Vec<Conflict>,
}

pub fn left(now: &State, delta: &Delta, marks: Option<&Value>) -> Result<Left> {
    let back = delta.back(now, How::Shared { marks })?;
    let mut then = now.clone();
    then.apply(&back.changes, Utc::now().timestamp_millis())?;
    let count = Delta::between(now, &then).count();
    Ok(Left {
        changes: if count == 0 { Vec::new() } else { back.changes },
        count,
        conflicts: back.conflicts,
    })
}

impl Left {
    pub fn is_nothing(&self) -> bool {
        self.count == 0 && self.conflicts.is_empty()
    }
}
