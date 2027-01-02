// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What is done when an answer does not come.

use std::time::Duration;

use anyhow::Result;
use penpot_sync_engine::cljs::Uuid;

use super::{Failed, Row, Server};

/// How long an answer that does not come is asked for again.
const PATIENCE: Duration = Duration::from_secs(60);
const AGAIN: Duration = Duration::from_secs(1);
const LOOK_AGAIN: Duration = Duration::from_secs(2);

/// Whether the server did not say it. What is not an error of a request is not asked again either.
fn is_silence(error: &anyhow::Error) -> bool {
    error.downcast_ref::<Failed>().is_some_and(|failed| !failed.is_answer())
}

impl Server {
    /// Asks again for a minute, and once at least, while the server does not answer. What it does say, also that it is an error, is not asked again. Only for what changes nothing.
    pub fn patient<T>(&self, ask: impl Fn() -> Result<T>) -> Result<T> {
        let began = self.clock.now();
        let mut is_first = true;
        loop {
            match ask() {
                Err(error) if is_silence(&error) && (is_first || self.clock.since(began) <= PATIENCE) => self.clock.sleep(AGAIN),
                answer => return answer,
            }
            is_first = false;
        }
    }

    /// The file as the list of its project has it, after a message that ended in an error. Without an answer the server may be saving it still: it is
    /// looked at until it is saved or a minute goes by, and only then it was not taken. `None`: nobody knows.
    pub fn row_after(&self, project: Uuid, id: Uuid, revn: u64, error: &Failed) -> Option<Row> {
        let began = self.clock.now();
        loop {
            let row = self.patient(|| self.row(project, id)).ok().flatten()?;
            if row.revn() != revn || error.is_answer() || self.clock.since(began) > PATIENCE {
                return Some(row);
            }
            self.clock.sleep(LOOK_AGAIN);
        }
    }
}
