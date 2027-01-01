// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Writes where the lines of the texts are, which the page of Penpot does a moment after they change.

use anyhow::Result;
use penpot_sync_engine::cljs::kw;

use crate::open::Open;

impl Open<'_> {
    /// The ones of the open page that changed.
    pub fn write_positions(&mut self) -> Result<()> {
        let page = self.page;
        for id in std::mem::take(&mut self.texts) {
            let Some(layer) = self.pages[page].objects.get(id).cloned() else {
                continue;
            };
            if layer.kind() != Some(kw::TEXT) {
                continue;
            }
            let lines = self.stage.text_positions(&layer)?;
            let mut layer = layer.as_ref().clone();
            layer.set(kw::POSITION_DATA, lines);
            let page = &mut self.pages[page];
            page.objects.set(id, layer);
            page.changed = true;
        }
        self.stage.update(&self.pages[page].objects)
    }

    /// `update-page-position-data`: the ones of the open page that do not say it.
    pub fn write_missing_positions(&mut self) -> Result<()> {
        let objects = self.now();
        let texts = objects.ids().filter(|id| {
            let layer = objects.get(*id);
            layer.is_some_and(|layer| layer.kind() == Some(kw::TEXT) && layer.get(kw::POSITION_DATA).is_nil())
        });
        let missing = texts.collect();
        let before = std::mem::replace(&mut self.texts, missing);
        self.write_positions()?;
        self.texts = before;
        Ok(())
    }
}
