// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What Penpot does to a page when somebody opens it.

use anyhow::Result;
use penpot_renderer::page::{Stage, resize_texts};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::value::Shape;

use crate::open::Open;

/// A text whose size is further than this from the one that it needs gets that one, in points.
const STALE: f64 = 1.0;

impl Open<'_> {
    /// The page that is open already is not touched.
    pub fn go_to(&mut self, page: usize) -> Result<()> {
        if self.page != page {
            self.write_positions()?;
            self.keep_only_now();
            self.page = page;
            self.show()?;
        }
        Ok(())
    }

    /// The program opens at the end each page that changed, so that the page mends in it what it mends when it is opened.
    pub fn visit(&mut self) -> Result<()> {
        for page in 0..self.pages.len() {
            if self.pages[page].changed {
                self.go_to(page)?;
            }
        }
        self.write_positions()
    }

    pub fn show(&mut self) -> Result<()> {
        let page = self.page;
        self.stage.load(&self.pages[page].objects)?;
        self.write_missing_positions()?;
        let stale = stale(&mut self.stage, &self.pages[page].objects)?;
        if !stale.is_empty() {
            let before = self.now().clone();
            let (stage, mut layers) = self.split(page);
            resize_texts(stage, &mut layers, &stale)?;
            // `:skip-component-sync?`
            self.overlook(page, &before);
        }
        Ok(())
    }
}

/// `sync-loaded-text-selrects`.
fn stale(stage: &mut Stage, objects: &Objects) -> Result<Vec<Uuid>> {
    let mut found = Vec::new();
    for layer in objects
        .ids()
        .filter_map(|id| objects.get(id))
        .filter(|layer| layer.kind() == Some(kw::TEXT))
    {
        let [width, height] = grows(layer);
        if !width && !height {
            continue;
        }
        let Some([needs_width, needs_height]) = stage.measure(layer.id())? else {
            continue;
        };
        let far = |side: Keyword, needed: f64| layer.get(side).as_number().is_some_and(|now| (now - needed).abs() > STALE);
        if (width && far(kw::WIDTH, needs_width)) || (height && far(kw::HEIGHT, needs_height)) {
            found.push(layer.id());
        }
    }
    Ok(found)
}

/// The sides of a text that come from what it says.
fn grows(layer: &Shape) -> [bool; 2] {
    let is = |key: Keyword, value: Keyword| layer.get(key).as_keyword() == Some(value);
    let to_the_right = is(kw::GROW_TYPE, Keyword::new("auto-width"));
    let down = to_the_right || is(kw::GROW_TYPE, kw::AUTO_HEIGHT);
    [
        to_the_right && !is(kw::LAYOUT_ITEM_H_SIZING, kw::FILL),
        down && !is(kw::LAYOUT_ITEM_V_SIZING, kw::FILL),
    ]
}
