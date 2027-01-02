// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Another component in the place of a copy of the open page, with the values of its tokens and the size of its texts: `swapComponent` of a plugin, and what
//! the page does after it.

use anyhow::{Context, Result};
use penpot_checks::plain::base_name;
use penpot_renderer::page::resize_texts;
use penpot_sync_engine::apply::apply;
use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::swap::{Swap, is_loop, swap};
use penpot_sync_engine::value::Shape;
use penpot_tokens::fonts::Fonts;
use penpot_tokens::write::{Active, write_in};

use crate::open::Open;
use crate::stopped::Stopped;
use crate::tokens::Asked;

impl Open<'_> {
    /// `chosen`: a copy of the component that goes in the place of `copy`. The page lays out later what comes back.
    pub fn exchange(&mut self, copy: Uuid, chosen: &Shape, fonts: &Fonts) -> Result<Asked> {
        let id = |key| chosen.get(key).as_uuid().context("a copy does not say its component");
        let asked = Swap {
            file: self.id,
            page: self.pages[self.page].id,
            copy,
            library: id(kw::COMPONENT_FILE)?,
            component: id(kw::COMPONENT_ID)?,
            keeps_touched: true,
        };
        self.pages[self.page].changed = true;
        self.take_opened();
        self.allow(&asked, chosen)?;
        let swapped = swap(&self.files, &asked)?;
        let before = self.now().clone();
        let objects = &mut self.pages[self.page].objects;
        for change in &swapped.changes {
            apply(objects, &change.action)?;
        }
        self.note_texts(&before);
        let active = Active::of(&self.files, self.id, fonts)?;
        let mut later = Asked {
            boards: swapped.boards,
            texts: Vec::new(),
        };
        if let Some(active) = active {
            let current = self.now().clone();
            let written = write_in(&active, &[copy], &current, &mut self.pages[self.page].objects)?;
            self.note_texts(&current);
            later.boards.extend(written.boards);
            later.texts.extend(written.texts);
        }
        self.bring_fonts()?;
        let (stage, mut layers) = self.split(self.page);
        // `update` is for the same layers in the same places.
        stage.load(layers.objects)?;
        resize_texts(stage, &mut layers, &swapped.texts)?;
        Ok(later)
    }

    fn allow(&self, asked: &Swap, chosen: &Shape) -> Result<()> {
        let refuse = |why: &str| {
            Err(Stopped::unsupported(format!(
                "the component of \"{}\" cannot go in {}: {why}",
                base_name(chosen),
                asked.copy
            )))
        };
        let Some(library) = self.files.get(&asked.library) else {
            return refuse("its library is not given");
        };
        if library.component(asked.component, false).is_none() {
            return refuse("it is not in its library any more");
        }
        let page = &self.pages[self.page];
        let Some(copy) = page.objects.get(asked.copy).filter(|copy| copy.shape_ref().is_some()) else {
            return refuse("there is no copy in that place");
        };
        if is_loop(&page.objects, copy, library, asked.component) {
            return refuse("it would be inside of itself");
        }
        if page.guides.has(asked.copy) {
            return refuse("that place has guides, and to swap it is not done yet");
        }
        Ok(())
    }

    /// The lines of the texts that are not as they were have to be measured.
    fn note_texts(&mut self, before: &Objects) {
        let now = &self.pages[self.page].objects;
        let is_other = |id: &Uuid| {
            now.get(*id)
                .is_some_and(|layer| layer.kind() == Some(kw::TEXT) && before.get(*id) != Some(layer))
        };
        let texts: Vec<Uuid> = now.ids().filter(is_other).collect();
        self.texts.retain(|id| now.contains(*id));
        self.texts.extend(texts);
    }
}
