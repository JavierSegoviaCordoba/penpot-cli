// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What a commit of the page says to who hears it.

use penpot_sync_engine::cljs::Uuid;

use crate::history::Group;

/// What made a commit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    /// What somebody asked for.
    Edit,
    /// The values of the tokens, in every page.
    Tokens,
    /// The boards, laid out again.
    Boards,
    /// The texts, measured again.
    Texts,
    /// A text, measured again because its font came.
    Font,
    /// The copies of a component.
    Sync,
    /// Where the lines of the texts are.
    Lines,
}

impl By {
    /// Whether it is added to the last thing that was done, and has no place of its own in the history.
    pub fn stacks(self) -> bool {
        matches!(self, Self::Boards | Self::Font)
    }
}

#[derive(Clone, Debug)]
pub struct Commit {
    pub by: By,
    pub group: Group,
    /// The layers that are not as they were, each one with the place of its page.
    pub layers: Vec<(usize, Uuid)>,
}
