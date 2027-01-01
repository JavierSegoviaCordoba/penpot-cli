// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The ids of what is new. They are numbered, so that two runs are equal, until somebody asks for the ones that can be saved.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use super::Uuid;

static LAST: AtomicU64 = AtomicU64::new(0);
static RANDOM: AtomicBool = AtomicBool::new(false);

/// From now on, in the whole program, a new id is random and nobody else has it.
pub fn use_random_ids() {
    RANDOM.store(true, Ordering::Relaxed);
}

pub fn next_id() -> Uuid {
    if RANDOM.load(Ordering::Relaxed) {
        random_id()
    } else {
        Uuid::numbered(LAST.fetch_add(1, Ordering::Relaxed) + 1)
    }
}

/// `app.common.uuid/random`, version 4, with the random keys that the standard library takes from the system.
pub fn random_id() -> Uuid {
    let half = || u128::from(RandomState::new().build_hasher().finish());
    let bits = (half() << 64) | half();
    Uuid::from_u128((bits & !(0xf << 76) & !(0x3 << 62)) | (0x4 << 76) | (0x2 << 62))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_random_id_says_its_version_and_is_not_repeated() {
        let (one, other) = (random_id(), random_id());
        assert_ne!(one, other);
        let text = one.to_string();
        assert_eq!(text.as_bytes()[14], b'4');
        assert!(matches!(text.as_bytes()[19], b'8' | b'9' | b'a' | b'b'));
    }
}
