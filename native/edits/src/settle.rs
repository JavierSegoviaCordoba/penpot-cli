// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What the page does after an edit, until it has nothing else to do.

use anyhow::{Context, Result};
use penpot_renderer::page::{lay_out_boards, resize_texts};
use penpot_sync_engine::cljs::Uuid;
use penpot_sync_engine::flex::reflow;

use crate::commit::By;
use crate::history::Group;
use crate::noted::Noted;
use crate::session::{Boards, Session, Texts};
use crate::text_size::same_sizes;
use crate::watch::{Turn, Watch};

impl<W: Watch> Session<'_, W> {
    /// `page/settle!` of the program.
    pub fn settle(&mut self) -> Result<()> {
        loop {
            self.heard.retain(|heard| !heard.components.is_empty());
            let waiting = [
                (Turn::Boards, !self.boards.is_empty()),
                (Turn::Texts, self.texts.is_some() || !self.unmeasured.is_empty()),
                (Turn::Components, !self.heard.is_empty()),
                (Turn::Fonts, !self.fonts_later.is_empty()),
            ];
            let waiting: Vec<Turn> = waiting.into_iter().filter(|(_, waits)| *waits).map(|(turn, _)| turn).collect();
            if waiting.is_empty() {
                let Some(changes) = self.watch.by_chance()? else { return Ok(()) };
                let group = self.history.new_group();
                self.commit_changes(By::Edit, group, &changes)?;
                self.heard.clear();
                continue;
            }
            match self.watch.turn(&waiting) {
                Turn::Boards => self.lay_out()?,
                Turn::Texts => self.measure()?,
                Turn::Fonts => self.take_fonts()?,
                Turn::Components => self.follow_components()?,
            }
        }
    }

    /// The places of the lines of the texts, which the page writes when nothing happens for a second, and everything is saved.
    pub fn end(&mut self) -> Result<()> {
        self.settle()?;
        let group = self.history.new_group();
        self.commit(By::Lines, group, |session| session.open.write_positions())?;
        self.heard.clear();
        Ok(())
    }

    /// `update-layout-positions`: the boards of each page at once.
    fn lay_out(&mut self) -> Result<()> {
        let mut pages: Vec<Boards> = Vec::new();
        for asked in std::mem::take(&mut self.boards) {
            match pages.iter_mut().find(|boards| boards.page == asked.page) {
                Some(boards) => boards.ids.extend(asked.ids),
                None => pages.push(asked),
            }
        }
        for Boards { page, ids } in pages {
            let at = match page {
                Some(id) => self.open.pages.iter().position(|page| page.id == id).context("a page is not there")?,
                None => self.open.page,
            };
            let group = self.history.stacked();
            self.commit(By::Boards, group, |session| session.lay_out_page(at, &ids))?;
        }
        Ok(())
    }

    fn lay_out_page(&mut self, page: usize, ids: &[Uuid]) -> Result<()> {
        let is_open = page == self.open.page;
        let order = &mut self.order;
        let (stage, mut layers) = self.open.split(page);
        let mut known = Vec::new();
        for id in ids.iter().filter(|id| **id != Uuid::ZERO && layers.objects.contains(**id)) {
            if !known.contains(id) {
                known.push(*id);
            }
        }
        if is_open {
            return lay_out_boards(stage, &mut Noted { layers, order }, &known);
        }
        let tree = reflow(layers.objects, &known).context("a page that is not open")?;
        layers.follow(&known, &tree)
    }

    /// `resize-wasm-text-debounce-commit`.
    fn measure(&mut self) -> Result<()> {
        let mut texts = self.texts.take().unwrap_or_default();
        if texts.alone && self.watch.joins_rewritten() {
            texts.ids.append(&mut self.rewritten);
            self.unmeasured.clear();
            texts.alone = false;
        }
        let Texts { ids, group, alone } = texts;
        let group = group.unwrap_or_else(|| self.history.new_group());
        self.resize(By::Texts, group, &ids, alone)
    }

    /// `apply-wasm-modifiers` with the sizes that some texts need. The components do not follow it when it is `alone`, nor when no text has another size.
    pub(crate) fn resize(&mut self, by: By, group: Group, ids: &[Uuid], alone: bool) -> Result<()> {
        self.unmeasured.retain(|id| !ids.contains(id));
        let same = same_sizes(&mut self.open.stage, &self.open.pages[self.open.page].objects, ids)?;
        let heard = self.heard.len();
        self.commit(by, group, |session| {
            let (stage, layers) = session.open.split(session.open.page);
            let order = &mut session.order;
            resize_texts(stage, &mut Noted { layers, order }, ids)
        })?;
        if alone || same {
            self.heard.truncate(heard);
        }
        Ok(())
    }

    /// `await-font-faces`
    fn take_fonts(&mut self) -> Result<()> {
        self.open.bring_fonts()?;
        self.open.stage.load(&self.open.pages[self.open.page].objects)?;
        for id in std::mem::take(&mut self.fonts_later) {
            let group = self.history.stacked();
            self.resize(By::Font, group, &[id], false)?;
        }
        Ok(())
    }

    /// `resize-wasm-text-all`.
    pub(crate) fn measure_later(&mut self, ids: &[Uuid], group: Option<u32>, alone: bool) {
        if ids.is_empty() {
            return;
        }
        let texts = self.texts.get_or_insert_default();
        texts.ids.extend(ids);
        texts.group = group.or(texts.group);
        texts.alone &= alone;
    }

    pub(crate) fn lay_out_later(&mut self, page: Option<Uuid>, ids: Vec<Uuid>) {
        if ids.iter().any(|id| *id != Uuid::ZERO) {
            self.boards.push(Boards { page, ids });
        }
    }
}
