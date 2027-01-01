// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! How long each part of the work takes.

use std::time::{Duration, Instant};

#[derive(Debug, Default)]
pub struct Clock {
    /// In the order in which each one was heard for the first time.
    pub parts: Vec<(&'static str, Duration)>,
}

impl Clock {
    /// A part that comes back is added to what it took before.
    pub fn time<T>(&mut self, part: &'static str, work: impl FnOnce() -> T) -> T {
        let start = Instant::now();
        let done = work();
        self.add(part, start.elapsed());
        done
    }

    pub fn add(&mut self, part: &'static str, took: Duration) {
        match self.parts.iter_mut().find(|(known, _)| *known == part) {
            Some((_, total)) => *total += took,
            None => self.parts.push((part, took)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_that_comes_back_is_one() {
        let mut clock = Clock::default();
        clock.add("a", Duration::from_secs(1));
        clock.add("b", Duration::from_secs(2));
        clock.add("a", Duration::from_secs(3));
        assert_eq!(clock.parts, [("a", Duration::from_secs(4)), ("b", Duration::from_secs(2))]);
    }
}
