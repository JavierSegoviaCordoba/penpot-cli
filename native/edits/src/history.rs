// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What one "undo" takes back together. Only the group of each commit is kept, because a component that changes in two groups is synced twice.

/// The commits with the same one are taken back together.
pub type Group = u32;

#[derive(Debug, Default)]
pub struct History {
    used: Group,
    /// The one of the last thing that can be taken back.
    last: Option<Group>,
}

impl History {
    pub fn new_group(&mut self) -> Group {
        self.used += 1;
        self.used
    }

    /// `get-stacked-undo-group`: what is added to the last thing that was done.
    pub fn stacked(&mut self) -> Group {
        self.last.unwrap_or_else(|| self.new_group())
    }

    /// Something that can be taken back was done.
    pub fn add(&mut self, group: Group) {
        self.last = Some(group);
    }
}
