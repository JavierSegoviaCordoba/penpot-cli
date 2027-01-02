// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The last looks before anything is sent.

use anyhow::Result;
use penpot_sync_engine::cljs::Uuid;

use super::Writer;
use crate::ending::State;
use crate::history::Record;
use crate::ready::Ready;

impl Writer<'_> {
    /// The writes of before that were cut in the middle, in any of these files, go back before the files are read.
    pub fn return_cut_ones_of(&mut self, files: &[Uuid]) -> Result<()> {
        let is_of_these = |record: &Record| record.files.iter().any(|file| files.iter().any(|id| id.to_string() == file.id));
        for cut in self.cut_ones().into_iter().filter(is_of_these) {
            self.server.say(&format!("\"{}\" was cut in the middle, and goes back first", cut.id));
            let back = self.return_all(cut, "the program was stopped while it wrote")?;
            if back.state == State::RollbackFailed {
                let why = format!(
                    "a write of before had been cut in the middle ({} {}), and has to be looked at first",
                    back.id,
                    back.state.word()
                );
                return Err(State::NothingWritten.stop(why));
            }
        }
        Ok(())
    }

    /// A write of before that was cut in the middle, in any of these files, goes back first. Then they are not as they were read.
    pub(super) fn return_cut_ones(&mut self, ready: &[Ready]) -> Result<()> {
        let is_of_these = |record: &Record| record.files.iter().any(|file| ready.iter().any(|ready| ready.id.to_string() == file.id));
        let Some(cut) = self.cut_ones().into_iter().find(is_of_these) else {
            return Ok(());
        };
        let back = self.return_all(cut, "the program was stopped while it wrote")?;
        Err(State::NothingWritten.stop(format!(
            "a write of before had been cut in the middle ({} {}): run it again",
            back.id,
            back.state.word()
        )))
    }

    /// Nobody has any of them open, each one with its name.
    pub fn check_free<'n>(&mut self, files: impl IntoIterator<Item = (Uuid, &'n str)>) -> Result<()> {
        for (id, name) in files {
            let free = self.presence.check_free(id, name);
            free.map_err(|why| State::NothingWritten.stop(why.to_string()))?;
        }
        Ok(())
    }

    /// Nobody has any of them open, and each one is as it was read.
    pub(super) fn check_all(&mut self, ready: &[Ready]) -> Result<()> {
        self.check_free(ready.iter().map(|file| (file.id, file.name.as_str())))?;
        for file in ready {
            let row = self.server.row(file.project, file.id)?;
            if row.is_none_or(|row| (row.revn(), row.vern()) != (file.revn, file.vern)) {
                return Err(State::NothingWritten.stop(format!("\"{}\" was saved by somebody else meanwhile, run it again", file.name)));
            }
        }
        Ok(())
    }
}
