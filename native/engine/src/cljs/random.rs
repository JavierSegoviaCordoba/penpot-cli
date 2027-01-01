// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Random bits, from the keys that the standard library takes from the system.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};

pub fn random_bits() -> u64 {
    RandomState::new().build_hasher().finish()
}
