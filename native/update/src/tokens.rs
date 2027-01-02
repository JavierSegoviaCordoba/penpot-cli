// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Writes the values of the tokens in all the pages, and lays out the open one after it: `propagate-workspace-tokens` of
//! `app.main.data.workspace.tokens.propagation`.

use anyhow::Result;
use penpot_renderer::page::{lay_out_boards, resize_texts};
use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::model::Objects;
use penpot_tokens::fonts::Fonts;
use penpot_tokens::write::{Active, write};

use crate::open::Open;

/// What the page lays out after the tokens, in the open page only, whatever the page that it comes from.
#[derive(Default)]
pub struct Asked {
    pub boards: Vec<Uuid>,
    pub texts: Vec<Uuid>,
}

impl Open<'_> {
    /// The open page goes first.
    pub fn write_tokens(&mut self, fonts: &Fonts) -> Result<Asked> {
        let mut asked = Asked::default();
        let mut files = self.files.clone();
        files.insert(self.id, penpot_sync_engine::model::File::new(self.value()?)?.into());
        let Some(active) = Active::of(&files, self.id, fonts)? else {
            return Ok(asked);
        };
        let current = self.now().clone();
        let guides_follow = self.differences.guides_in_every_page;
        let others = (0..self.pages.len()).filter(|page| *page != self.page);
        for place in std::iter::once(self.page).chain(others) {
            let page = &mut self.pages[place];
            let before = (guides_follow && place != self.page && !page.guides.is_empty()).then(|| page.objects.clone());
            let written = write(&active, page.id, &current, &mut page.objects)?;
            // One that was given before stays: the page is read with it.
            page.background = written.background.or(page.background.take());
            page.guides.put(&written.guides);
            for id in before.iter().flat_map(|_| &written.changed) {
                let before = before.as_ref().and_then(|before| before.get(*id));
                if let (Some(before), Some(after)) = (before, page.objects.get(*id)) {
                    page.guides.follow(before, after);
                }
            }
            page.changed |= !written.changed.is_empty() || page.has_new_data();
            if place == self.page {
                let is_text = |id: &Uuid| {
                    let layer = page.objects.get(*id);
                    layer.is_some_and(|layer| layer.kind() == Some(kw::TEXT))
                };
                self.texts.extend(written.changed.iter().copied().filter(is_text));
            } else {
                page.changed |= forget_lines(&mut page.objects);
            }
            asked.boards.extend(written.boards);
            asked.texts.extend(written.texts);
        }
        self.bring_fonts()?;
        self.stage.update(&self.pages[self.page].objects)?;
        Ok(asked)
    }

    pub fn lay_out_tokens(&mut self, asked: &Asked) -> Result<()> {
        let (stage, mut layers) = self.split(self.page);
        lay_out_boards(stage, &mut layers, &asked.boards)?;
        resize_texts(stage, &mut layers, &asked.texts)
    }
}

/// The lines of the texts of a page that is not open are written when somebody opens it.
fn forget_lines(objects: &mut Objects) -> bool {
    let has_lines = |id: &Uuid| {
        let layer = objects.get(*id);
        layer.is_some_and(|layer| layer.kind() == Some(kw::TEXT) && layer.has(kw::POSITION_DATA))
    };
    let texts: Vec<Uuid> = objects.ids().filter(has_lines).collect();
    for id in &texts {
        let Some(layer) = objects.get(*id) else {
            continue;
        };
        let mut layer = layer.as_ref().clone();
        layer.remove(kw::POSITION_DATA);
        objects.set(*id, layer);
    }
    !texts.is_empty()
}
