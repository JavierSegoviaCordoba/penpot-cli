// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Who looks at the edits while they are done, to compare them with the ones of Penpot.

use anyhow::Result;
use penpot_sync_engine::cljs::Uuid;
use penpot_sync_engine::model::Change;
use penpot_update::Open;

use crate::commit::Commit;

/// What the page has to do and has not done yet. In Penpot three timers say which one goes first: the boards wait for the next tenth of a second,
/// the texts for 40 ms of silence, and the components for nothing. But each one takes longer than that, so the three are late, and the one that
/// waits for the components always starts to count last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    Boards,
    Texts,
    /// The texts whose font was not in the renderer.
    Fonts,
    Components,
}

pub trait Watch {
    /// Which of these goes first. They come in the usual order.
    fn turn(&mut self, waiting: &[Turn]) -> Turn {
        waiting[0]
    }

    /// Whether the texts that say something else are measured now, with the ones that a sync changed. The program in ClojureScript asks for them when
    /// the page is silent for a tenth of a second.
    fn joins_rewritten(&mut self) -> bool {
        true
    }

    /// The layers of the page are already as the commit leaves them.
    fn committed(&mut self, _commit: &Commit, _open: &Open) -> Result<()> {
        Ok(())
    }

    /// Something that the page did now only because of its timers, and that has to be here too so that what comes after it can be compared.
    fn by_chance(&mut self) -> Result<Option<Vec<Change>>> {
        Ok(None)
    }

    /// A component is marked as changed now, and its copies come after it.
    fn touched(&mut self, _component: Uuid) -> Result<()> {
        Ok(())
    }
}

/// Nobody looks.
pub struct Alone;

impl Watch for Alone {}
