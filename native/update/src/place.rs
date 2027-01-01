// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Puts some layers of the open page where they have to be, the outer ones first: `put-in-place!` of `penpot-cli.laying-out`.

use anyhow::Result;
use penpot_checks::design::Design;
use penpot_checks::keep::outermost::outermost;
use penpot_sync_engine::cljs::Uuid;
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::value::Rect;

use crate::frames::change;
use crate::open::Open;

const MOST_TIMES: usize = 4;

impl Open<'_> {
    /// `odd`: the layers that are not where they have to be, and that place.
    pub fn put_in_place(&mut self, odd: impl Fn(&Objects, &Design) -> Vec<(Uuid, Rect)>) -> Result<()> {
        for _ in 0..MOST_TIMES {
            let changes = outermost(self.now(), &odd(self.now(), &self.design()?));
            if changes.is_empty() {
                break;
            }
            let (stage, mut layers) = self.split(self.page);
            change(stage, &mut layers, &changes)?;
            self.write_positions()?;
        }
        Ok(())
    }
}
