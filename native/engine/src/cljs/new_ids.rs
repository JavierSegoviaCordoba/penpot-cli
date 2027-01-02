// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The ids of what is new: the ones of Penpot, unless a test chooses the counter.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex, OnceLock, PoisonError};

use super::Uuid;
use super::random::random_bits;
use super::time_ids::TimeIds;

static MAKER: LazyLock<Mutex<TimeIds>> = LazyLock::new(|| Mutex::new(TimeIds::new()));
static COUNTER: OnceLock<AtomicU64> = OnceLock::new();
static CHOSEN: Mutex<VecDeque<Uuid>> = Mutex::new(VecDeque::new());
static NOT_FOR_CELLS: AtomicBool = AtomicBool::new(false);

/// Only for tests and for comparing with a recorded run: from now on, in the whole program, the new ids are 1, 2, 3…
/// They are repeated in the next run, so nothing that has them can be saved.
pub fn use_numbered_ids() {
    COUNTER.get_or_init(AtomicU64::default);
}

/// Only for comparing with a recorded run: the next new ids are these ones, and when they end, the usual ones.
pub fn use_these_ids(ids: impl IntoIterator<Item = Uuid>) {
    CHOSEN.lock().unwrap_or_else(PoisonError::into_inner).extend(ids);
}

/// Only for comparing with many recorded answers: the ids that nobody took are not for the next one.
pub fn forget_these_ids() {
    CHOSEN.lock().unwrap_or_else(PoisonError::into_inner).clear();
}

/// Only for comparing with a recorded run: the chosen ids are not for the cells of a grid. Penpot makes some that go away at once, so nobody knows their ids.
pub fn keep_these_ids_from_cells() {
    NOT_FOR_CELLS.store(true, Ordering::Relaxed);
}

/// `app.common.uuid/next`.
pub fn next_id() -> Uuid {
    let chosen = CHOSEN.lock().unwrap_or_else(PoisonError::into_inner).pop_front();
    chosen.unwrap_or_else(own_id)
}

/// `app.common.uuid/next` for a cell of a grid.
pub fn next_cell_id() -> Uuid {
    if NOT_FOR_CELLS.load(Ordering::Relaxed) { own_id() } else { next_id() }
}

fn own_id() -> Uuid {
    match COUNTER.get() {
        Some(last) => Uuid::numbered(last.fetch_add(1, Ordering::Relaxed) + 1),
        None => MAKER.lock().unwrap_or_else(PoisonError::into_inner).next(),
    }
}

/// `app.common.uuid/random`, version 4.
pub fn random_id() -> Uuid {
    let bits = (u128::from(random_bits()) << 64) | u128::from(random_bits());
    Uuid::from_u128((bits & !(0xf << 76) & !(0x3 << 62)) | (0x4 << 76) | (0x2 << 62))
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::thread;

    use super::*;

    /// `user-provided-regex` of `app.common.uuid`, with the version that is expected.
    fn accepted(id: Uuid, version: u8) -> bool {
        let text = id.to_string();
        let bytes = text.as_bytes();
        bytes.len() == 36
            && bytes.iter().enumerate().all(|(at, byte)| match at {
                8 | 13 | 18 | 23 => *byte == b'-',
                14 => *byte == version,
                19 => matches!(byte, b'8' | b'9' | b'a' | b'b'),
                _ => matches!(byte, b'0'..=b'9' | b'a'..=b'f'),
            })
    }

    #[test]
    fn a_random_id_says_its_version_and_is_not_repeated() {
        let (one, other) = (random_id(), random_id());
        assert_ne!(one, other);
        assert!(accepted(one, b'4') && accepted(other, b'4'));
    }

    #[test]
    fn without_choosing_the_ids_are_the_ones_of_penpot_and_no_thread_repeats_one() {
        let (threads, each) = (8, 30_000);
        let made: Vec<Uuid> = thread::scope(|scope| {
            let running: Vec<_> = (0..threads)
                .map(|_| scope.spawn(|| (0..each).map(|_| next_id()).collect::<Vec<_>>()))
                .collect();
            running.into_iter().flat_map(|thread| thread.join().unwrap()).collect()
        });
        assert!(made.iter().all(|id| accepted(*id, b'8')));
        assert_eq!(made.iter().collect::<HashSet<_>>().len(), threads * each);
    }
}
