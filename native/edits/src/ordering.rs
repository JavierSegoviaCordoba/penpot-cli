// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The order of the layers of a board: the operation `order`, with the `children` of the plugins, and `vertical-order-selected`.

use anyhow::{Context, Result, bail, ensure};
use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::component::{has_layout, in_copy};
use penpot_sync_engine::model::{Action, Change};
use rustc_hash::FxHashSet;
use serde::Deserialize;

use crate::commit::By;
use crate::gridding::Where;
use crate::session::Session;
use crate::watch::Watch;

/// Where a layer goes among the ones of its board.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum At {
    Front,
    Back,
    Forward,
    Backward,
}

impl At {
    /// `z-order-location`: a flex has its layers the other way around.
    fn turned(self) -> Self {
        match self {
            Self::Front => Self::Back,
            Self::Back => Self::Front,
            Self::Forward => Self::Backward,
            Self::Backward => Self::Forward,
        }
    }

    /// The new place of the layer that is in `now`, of `count`.
    fn place(self, now: usize, count: usize) -> usize {
        match self {
            Self::Front => count,
            Self::Back => 0,
            Self::Forward => count.min(now + 2),
            Self::Backward => now.saturating_sub(1),
        }
    }
}

impl<W: Watch> Session<'_, W> {
    /// What the operation asks for: all the children, an index, or one of the places.
    pub(crate) fn put_in_order(&mut self, id: &str, children: Option<&[String]>, index: Option<usize>, at: Option<At>) -> Result<()> {
        match (children, index, at) {
            (Some(children), ..) => self.order(id, children),
            (None, Some(index), _) => self.move_to(id, None, Where::Index(Some(index))),
            (None, None, Some(at)) => self.raise(id, at),
            (None, None, None) => bail!("at is front, back, forward or backward"),
        }
    }

    /// `vertical-order-selected`
    fn raise(&mut self, id: &str, at: At) -> Result<()> {
        let id = self.layer(id)?;
        let objects = self.open.now();
        let layer = objects.get(id).context("the layer is not there")?;
        let parent = layer.parent_id().and_then(|id| objects.get(id)).context("the layer has no board")?;
        ensure!(!in_copy(parent), "the layers of a copy cannot have another order");
        let at = if has_layout(parent, kw::FLEX) { at.turned() } else { at };
        let now = parent.children().iter().position(|child| *child == id);
        let index = at.place(now.context("the board does not have the layer")?, parent.children().len());
        let change = Change {
            container: self.here(),
            action: Action::Move {
                parent_id: parent.id(),
                shapes: vec![id],
                index: Some(index),
                ignore_touched: false,
                allow_altering_copies: false,
            },
        };
        let group = self.history.new_group();
        self.commit_changes(By::Edit, group, &[change])?;
        self.lay_out_later(None, vec![id]);
        Ok(())
    }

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
