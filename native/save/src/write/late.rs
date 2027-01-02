// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A save that was sent and that nobody saw there can still be on its way, in the server or before it. It may not arrive once all was said to be as before.

use std::time::Duration;

use anyhow::{Result, bail};
use penpot_sync_engine::cljs::Keyword;

use super::give_back::{Touched, revn};
use super::{Left, Writer};
use crate::delta::Delta;
use crate::state::State;

const AGAIN: Duration = Duration::from_secs(2);
const TRIES: usize = 10;

pub(super) fn vern(file: &State) -> u64 {
    file.number(Keyword::new("vern"))
}

impl Writer<'_> {
    /// The server gives the file another `vern` when it puts a version back, and refuses every save that was made for the one of before. So the version of
    /// before is put back over itself, and what was on its way is taken away, if it arrived first, or refused. `before`: its `vern` until now. Gives the file as it is then.
    ///
    /// Only for a file that nobody saved since its version. One that somebody did save stays as it is.
    pub(super) fn close_the_way(&self, file: &Touched, delta: &Delta, before: u64) -> Result<(State, Left)> {
        let Some(version) = file.version else {
            return self.look(file, delta);
        };
        for _ in 0..TRIES {
            self.restore(file, version);
            let (now, left) = self.look(file, delta)?;
            // With a save that came in the middle the server does not put it back, and it is not for this to take that one away.
            if vern(&now) != before || revn(&now) != file.revn {
                return Ok((now, left));
            }
            self.server.clock.sleep(AGAIN);
        }
        bail!("its save may still be on its way, and the server does not close the door to it")
    }
}
