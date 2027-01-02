// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A save that was sent and that nobody saw there can still be on its way, in the server or before it. It may not arrive once all was said to be as before.

use std::time::Duration;

use anyhow::{Context, Result, bail};
use penpot_sync_engine::cljs::{Keyword, Uuid};

use super::Writer;
use super::give_back::{Touched, revn};
use crate::server::{Numbers, Put};
use crate::state::State;

const AGAIN: Duration = Duration::from_secs(2);
const TRIES: usize = 10;

pub(super) fn numbers(file: &State) -> Numbers {
    Numbers {
        revn: revn(file),
        vern: file.number(Keyword::new("vern")),
    }
}

impl Writer<'_> {
    /// Puts a version over the file, that was `before`, and gives back what somebody saved at the same moment.
    pub(super) fn put_version(&self, file: &Touched, now: &State, version: Uuid, before: Numbers) -> Result<Put> {
        let project = now.file.get(Keyword::new("project-id")).as_uuid().context("the file has no project")?;
        self.server.put_version((project, file.id), version, before)
    }

    /// A version of the file as it is now, and its number: a save may have come since `now` was read, and it is in the version.
    fn version_of_now(&self, file: &Touched) -> Result<(Uuid, u64)> {
        let id = self.server.make_version(file.id, "before penpot-cli closes the way to a save")?;
        let known = self.server.versions(file.id)?;
        let version = known.iter().find(|version| version.id == id);
        Ok((id, version.context("the server does not say the version that it made")?.revn))
    }

    /// The server gives the file another `vern` when it puts a version back, and refuses every save that was made for the one of before. So a version of the
    /// file as it is now is put over itself, and what was on its way is there already, or refused. Gives how many saves came meanwhile.
    pub(super) fn close_the_way(&self, file: &Touched, mut now: State) -> Result<u64> {
        for _ in 0..TRIES {
            // The one of before is the same when nobody saved since then.
            let own = file.version.filter(|_| revn(&now) == file.revn);
            let (version, number) = own.map_or_else(|| self.version_of_now(file), |own| Ok((own, file.revn)))?;
            let before = Numbers {
                revn: number,
                ..numbers(&now)
            };
            let put = self.put_version(file, &now, version, before);
            if own.is_none() {
                self.server.drop_version(file.id, version);
            }
            match put? {
                Put::Done => return Ok(number - revn(&now).min(number)),
                Put::Saved(count) => return Ok(number - revn(&now).min(number) + count),
                Put::Not => self.server.clock.sleep(AGAIN),
            }
            now = self.file_now(file.id)?;
        }
        bail!("its save may still be on its way, and the server does not close the way to it")
    }
}
