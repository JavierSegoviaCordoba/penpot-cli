// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The pieces that somebody swapped, and that the sync took out of their place, have again what the layer of that place says.

use anyhow::Result;
use penpot_checks::design::Design;
use penpot_checks::keep::out_of_place::{OutOfPlace, out_of_place};
use penpot_sync_engine::cljs::Uuid;
use penpot_sync_engine::value::{Map, Shape};

use crate::mending::Mend;
use crate::open::Open;

impl Mend for OutOfPlace {
    fn page(&self) -> Uuid {
        self.page
    }

    fn layer(&self) -> Uuid {
        self.layer
    }

    fn size(&self) -> &Map {
        &self.size
    }

    fn mended(&self, layer: &Shape) -> Result<Shape> {
        Ok(OutOfPlace::mended(self, layer))
    }
}

impl Open<'_> {
    /// `before`: the file before the sync.
    pub fn put_swapped_in_place(&mut self, before: &Design) -> Result<()> {
        let wanted = out_of_place(before, &self.design()?);
        self.mend(wanted)
    }
}
