// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What goes wrong on purpose.

use std::collections::HashMap;

use super::World;

pub type Meanwhile = Box<dyn FnOnce(&mut World) + Send>;

pub enum Fault {
    /// It answers this without doing anything.
    Says(u16),
    /// It does it, and answers this.
    DoesAndSays(u16),
    /// It does it, and the connection ends without an answer.
    DoesAndHangsUp,
    /// It does it, and the answer never comes, but Penpot is there.
    DoesAndIsSlow,
    /// It is on its way until `World::arrives`, and the answer never comes.
    IsOnItsWay,
    /// What was on its way arrives, and it answers this without doing anything.
    ArrivesAndSays(u16),
    /// It does nothing, never answers, and from then on Penpot is down.
    GoesDown,
    /// It does it, and from then on nobody says anything, not even that it is there.
    DoesAndGoesSilent,
    /// It does nothing, and from then on the same.
    GoesSilent,
    /// Something happens just before it.
    Before(Meanwhile),
    /// Something happens just after it.
    After(Meanwhile),
}

#[derive(Default)]
pub struct Faults(HashMap<String, HashMap<usize, Fault>>, HashMap<String, usize>);

impl Faults {
    pub fn add(&mut self, command: &str, n: usize, fault: Fault) {
        self.0.entry(command.into()).or_default().insert(n, fault);
    }

    /// Counts one more.
    pub fn next(&mut self, command: &str) -> Option<Fault> {
        let count = self.1.entry(command.into()).or_default();
        *count += 1;
        self.0.get_mut(command)?.remove(count)
    }

    pub fn count(&self, command: &str) -> usize {
        self.1.get(command).copied().unwrap_or_default()
    }
}
