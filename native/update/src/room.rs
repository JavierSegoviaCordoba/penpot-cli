// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! How much memory the files that are done at the same time can take. Without it, two big ones together would take as much as all the others.

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

/// What a file takes while it is done, for each byte that it has in transit: measured, with what the one before leaves behind.
const TIMES: usize = 2;

pub struct Room {
    /// Nothing when nobody says it.
    most: Option<usize>,
    used: Mutex<usize>,
    left: Condvar,
}

/// The place of a file, until it ends.
pub struct Place<'a> {
    room: &'a Room,
    takes: usize,
}

impl Room {
    /// `most`: in MB.
    pub fn new(most: Option<usize>) -> Self {
        Self {
            most: most.map(|most| most * 1_000_000),
            used: Mutex::new(0),
            left: Condvar::new(),
        }
    }

    fn used(&self) -> MutexGuard<'_, usize> {
        self.used.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits until a file of those bytes fits. One that never would goes alone.
    pub fn take(&self, bytes: usize) -> Place<'_> {
        let takes = bytes * TIMES;
        let is_full = |used: &mut usize| *used > 0 && self.most.is_some_and(|most| *used + takes > most);
        let mut used = self.left.wait_while(self.used(), is_full).unwrap_or_else(PoisonError::into_inner);
        *used += takes;
        drop(used);
        Place { room: self, takes }
    }
}

impl Drop for Place<'_> {
    fn drop(&mut self) {
        *self.room.used() -= self.takes;
        self.room.left.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;

    use super::*;

    const MB: usize = 1_000_000;

    #[test]
    fn only_what_fits_is_done_at_the_same_time_and_a_big_one_goes_alone() {
        let (room, used, most) = (Room::new(Some(100)), AtomicUsize::new(0), AtomicUsize::new(0));
        thread::scope(|scope| {
            for size in [10, 20, 30, 15, 200, 5] {
                let (room, used, most) = (&room, &used, &most);
                scope.spawn(move || {
                    let _place = room.take(size * MB);
                    let now = used.fetch_add(size * TIMES, Ordering::SeqCst) + size * TIMES;
                    assert!(now <= 100 || now == size * TIMES, "{now}");
                    most.fetch_max(now, Ordering::SeqCst);
                    thread::yield_now();
                    used.fetch_sub(size * TIMES, Ordering::SeqCst);
                });
            }
        });
        assert_eq!(most.into_inner(), 200 * TIMES);
        assert_eq!(*room.used(), 0);
    }

    #[test]
    fn without_a_most_all_fit() {
        let room = Room::new(None);
        let _all = [room.take(1000 * MB), room.take(1000 * MB)];
        assert_eq!(*room.used(), 2000 * MB * TIMES);
    }
}
