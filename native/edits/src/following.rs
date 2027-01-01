// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The copies of the components that changed: `watch-component-changes`, `component-changed` and `sync-file` of
//! `app.main.data.workspace.libraries`.

use anyhow::{Context, Result};
use penpot_sync_engine::cljs::Uuid;
use penpot_sync_engine::sync::{Assets, Task, frames, sync};
use penpot_update::text_sizes::to_measure;
use rustc_hash::FxHashSet;

use crate::commit::By;
use crate::history::Group;
use crate::session::Session;
use crate::watch::Watch;

impl<W: Watch> Session<'_, W> {
    /// Every commit that came since the last time is looked at together, and then its components go one after another. What they change waits for
    /// the next time.
    pub(crate) fn follow_components(&mut self) -> Result<()> {
        let mut seen = FxHashSet::default();
        for heard in std::mem::take(&mut self.heard) {
            for component in heard.components {
                if seen.insert((component, heard.group)) {
                    self.watch.touched(component)?;
                    self.touched.insert(component);
                    self.follow(component, heard.group)
                        .with_context(|| format!("the copies of {component}"))?;
                }
            }
        }
        Ok(())
    }

    fn follow(&mut self, component: Uuid, group: Group) -> Result<()> {
        self.put_layers();
        let task = Task {
            file: self.open.id,
            library: self.open.id,
            assets: Some(Assets::Components),
            asset: Some(component),
        };
        let changes = sync(&self.open.files, &task)?.redo;
        if changes.is_empty() {
            return Ok(());
        }
        let boards = frames(self.open.file(), &changes);
        let open = self.open.pages[self.open.page].id;
        let texts = to_measure(&changes, open, self.open.now());
        self.commit_changes(By::Sync, group, &changes)?;
        self.measure_later(&texts, Some(group), true);

        let mut pages: Vec<(Uuid, Vec<Uuid>)> = Vec::new();
        for (page, board) in boards {
            match pages.iter_mut().find(|(known, _)| *known == page) {
                Some((_, ids)) => ids.push(board),
                None => pages.push((page, vec![board])),
            }
        }
        match pages.iter_mut().find(|(page, _)| *page == open) {
            Some((_, ids)) => ids.extend(&texts),
            None => pages.push((open, texts)),
        }
        for (page, ids) in pages {
            self.lay_out_later(Some(page), ids);
        }
        Ok(())
    }
}
