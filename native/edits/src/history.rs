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
    /// The one of the transaction that is open.
    together: Option<Group>,
}

impl History {
    pub fn new_group(&mut self) -> Group {
        if let Some(group) = self.together {
            return group;
        }
        self.used += 1;
        self.used
    }

    /// `start-undo-transaction`: what comes is one thing. Says what `end_together` needs.
    pub fn start_together(&mut self) -> Option<Group> {
        let before = self.together;
        self.together = Some(self.new_group());
        before
    }

    /// `commit-undo-transaction`
    pub fn end_together(&mut self, before: Option<Group>) {
        self.together = before;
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
