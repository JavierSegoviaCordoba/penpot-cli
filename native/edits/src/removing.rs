// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Layers that go away: the operation `remove`, with `delete-shapes` of the page.

use anyhow::{Context, Result, bail};
use penpot_sync_engine::apply::resize_parents;
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::component::in_copy;
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::model::tree::parent_ids;

use crate::commit::By;
use crate::marked::{Way, mark};
use crate::session::Session;
use crate::watch::Watch;

impl<W: Watch> Session<'_, W> {
    /// All of them are looked at before the first one goes.
    pub(crate) fn remove(&mut self, ids: &[String]) -> Result<()> {
        if ids.is_empty() {
            bail!("say the layer");
        }
        let mut layers = Vec::new();
        for id in ids {
            let id = self.layer(id)?;
            check_copy(self.open.now(), id)?;
            layers.push(id);
        }
        for id in layers {
            if !self.open.now().contains(id) {
                bail!("a layer and one that is inside of it, in the same remove, is not done yet");
            }
            if is_inside_copy(self.open.now(), id) {
                self.together(|session| session.hide_piece(id))?;
            } else {
                self.together(|session| session.remove_layer(id))?;
            }
        }
        Ok(())
    }

    /// `delete-shapes` of a layer that a copy got from its component: Penpot does not take it away, it hides it.
    fn hide_piece(&mut self, id: Uuid) -> Result<()> {
        let parents = parent_ids(self.open.now(), id);
        let page = self.open.page;
        let group = self.history.new_group();
        self.commit(By::Edit, group, |session| {
            let objects = &mut session.open.pages[page].objects;
            let before = objects.clone();
            objects.update(id, |layer| layer.set(kw::HIDDEN, true));
            mark(&before, objects, &[id], Way::default())?;
            resize_parents(objects, &parents)?;
            session.open.stage.update(objects)
        })?;
        self.fix_sizes(&parents)?;
        self.lay_out_later(None, parents);
        Ok(())
    }

    /// `delete-shapes`
    fn remove_layer(&mut self, id: Uuid) -> Result<()> {
        let parents = parent_ids(self.open.now(), id);
        let gone = self.deletion(id)?;
        self.leave_data(&gone)?;
        let group = self.history.new_group();
        self.commit_changes(By::Edit, group, &gone.changes)?;
        // A group that was left empty went too.
        let parents: Vec<Uuid> = parents.into_iter().filter(|id| self.open.now().contains(*id)).collect();
        self.fix_sizes(&parents)?;
        self.lay_out_later(None, parents);
        Ok(())
    }

    /// `fix-hug-parents-sizing`
    pub(crate) fn fix_sizes(&mut self, parents: &[Uuid]) -> Result<()> {
        self.update(parents, &[], |parent, objects| {
            let sides = penpot_update::hugging::collapsed(objects, parent);
            sides.into_iter().for_each(|side| parent.set(side, Keyword::new("fix")));
            Ok(())
        })
    }
}

/// `checkRemove` of the program.
fn check_copy(objects: &Objects, id: Uuid) -> Result<()> {
    let layer = objects.get(id).context("the layer is not there")?;
    if id == Uuid::ZERO {
        bail!("the root of a page cannot go");
    }
    if is_inside_copy(objects, id) && layer.get(kw::HIDDEN).truthy() {
        bail!("the layer is inside a copy and already hidden: Penpot only hides the layers of a copy, so it cannot be removed");
    }
    Ok(())
}

fn is_inside_copy(objects: &Objects, id: Uuid) -> bool {
    parent_ids(objects, id)
        .iter()
        .filter_map(|id| objects.get(*id))
        .any(|parent| in_copy(parent))
}
