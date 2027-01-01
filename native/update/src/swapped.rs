// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The pieces that somebody swapped, and that the sync took out of their place, have again what the layer of that place says.

use anyhow::Result;
use penpot_checks::design::Design;
use penpot_checks::keep::out_of_place::out_of_place;

use crate::open::Open;

impl Open<'_> {
    /// `before`: the file before the sync.
    pub fn put_swapped_in_place(&mut self, before: &Design) -> Result<()> {
        let wanted = out_of_place(before, &self.design()?);
        for page in 0..self.pages.len() {
            let id = self.pages[page].id;
            let here: Vec<_> = wanted.iter().filter(|piece| piece.page == id).collect();
            if here.is_empty() {
                continue;
            }
            self.go_to(page)?;
            let (stage, mut layers) = self.split(page);
            for piece in here {
                anyhow::ensure!(
                    piece.size.is_empty(),
                    "the swapped piece {} gets another size, which is not done here",
                    piece.layer
                );
                let layer = layers.objects.get(piece.layer).map(|layer| piece.mended(layer));
                layer.into_iter().for_each(|layer| layers.put(layer));
            }
            stage.update(layers.objects)?;
        }
        Ok(())
    }
}
