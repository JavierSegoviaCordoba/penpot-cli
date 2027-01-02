// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Takes the changes of a library: `sync-file` of `app.main.data.workspace.libraries`, with the layout that comes after it.

use anyhow::{Context, Result};
use penpot_renderer::page::{lay_out_boards, resize_texts};
use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::flex::reflow;
use penpot_sync_engine::model::{Action, Change, ContainerId};
use penpot_sync_engine::sync::{Task, frames, sync};

use crate::open::Open;
use crate::text_sizes::to_measure;

/// What has to be laid out after a sync.
#[derive(Default)]
pub struct Synced {
    /// A page and a board of it.
    pub boards: Vec<(Uuid, Uuid)>,
    pub texts: Vec<Uuid>,
}

impl Synced {
    pub fn is_empty(&self) -> bool {
        self.boards.is_empty() && self.texts.is_empty()
    }

    pub fn extend(&mut self, other: Self) {
        self.boards.extend(other.boards);
        self.texts.extend(other.texts);
    }
}

impl Open<'_> {
    pub fn changes_of(&self, library: Uuid) -> Result<Vec<Change>> {
        let task = Task {
            file: self.id,
            library,
            assets: None,
            asset: None,
        };
        Ok(sync(&self.files, &task)?.redo)
    }

    pub fn take(&mut self, changes: &[Change]) -> Result<Synced> {
        let boards = frames(self.file(), changes);
        let page = ContainerId::Page(self.pages[self.page].id);
        let texts = to_measure(changes, self.pages[self.page].id, self.now());
        let mut file = self.file().clone();
        file.apply(changes)?;
        self.replace(file, |id| changes.iter().any(|change| change.container == ContainerId::Page(id)))?;
        let objects = &self.pages[self.page].objects;
        let layers = changes
            .iter()
            .filter(|change| change.container == page)
            .filter_map(|change| match &change.action {
                Action::Modify { id, .. } | Action::Add { id, .. } => Some(*id),
                _ => None,
            });
        let is_text = |id: &Uuid| objects.get(*id).is_some_and(|layer| layer.kind() == Some(kw::TEXT));
        self.texts.extend(layers.filter(is_text));
        // A text that is given before its new font is measured with another one.
        self.bring_fonts()?;
        self.stage.load(&self.pages[self.page].objects)?;
        Ok(Synced { boards, texts })
    }

    pub fn lay_out_synced(&mut self, Synced { boards, texts }: Synced) -> Result<()> {
        for page in 0..self.pages.len() {
            let id = self.pages[page].id;
            let mut ids: Vec<Uuid> = boards.iter().filter(|(page, _)| *page == id).map(|(_, board)| *board).collect();
            let is_open = page == self.page;
            let (stage, mut layers) = self.split(page);
            if is_open {
                ids.extend(&texts);
                lay_out_boards(stage, &mut layers, &ids)?;
            } else {
                ids.retain(|id| *id != Uuid::ZERO && layers.objects.contains(*id));
                let tree = reflow(layers.objects, &ids).context("a page that is not open")?;
                layers.follow(&ids, &tree)?;
            }
        }
        let before = self.own.is_some().then(|| self.now().clone());
        let (stage, mut layers) = self.split(self.page);
        resize_texts(stage, &mut layers, &texts)?;
        if let Some(before) = before {
            // `:skip-component-sync?`
            self.overlook(self.page, &before);
        }
        Ok(())
    }
}
