// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The order of the layers of a board: the operation `order`, with the `children` of the plugins.

use anyhow::{Context, Result, bail};
use penpot_sync_engine::cljs::Uuid;
use penpot_sync_engine::component::in_copy;
use penpot_sync_engine::model::{Action, Change};
use rustc_hash::FxHashSet;

use crate::commit::By;
use crate::session::Session;
use crate::watch::Watch;

impl<W: Watch> Session<'_, W> {
    /// `reorder-children`, with `naturalChildOrdering`.
    pub(crate) fn order(&mut self, id: &str, children: &[String]) -> Result<()> {
        let id = self.layer(id)?;
        let mut shapes = Vec::new();
        // Penpot turns them around also in a board that is not a flex.
        for child in children.iter().rev() {
            shapes.push(self.layer(child)?);
        }
        let parent = self.open.now().get(id).context("the layer is not in the page of its children")?;
        if in_copy(parent) {
            bail!("the layers of a copy cannot have another order");
        }
        let set = |ids: &[Uuid]| ids.iter().copied().collect::<FxHashSet<_>>();
        if set(&shapes) != set(parent.children()) {
            bail!("children has to say all the layers of the board, and no other");
        }
        let change = Change {
            container: self.here(),
            action: Action::Reorder {
                parent_id: id,
                shapes,
                allow_altering_copies: false,
            },
        };
        let group = self.history.new_group();
        self.commit_changes(By::Edit, group, &[change])?;
        self.lay_out_later(None, vec![id]);
        Ok(())
    }
}
