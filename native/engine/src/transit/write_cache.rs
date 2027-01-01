// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `WriteCache` of transit: which texts have been written and their codes.

use rustc_hash::FxHashMap;

use super::cache;

#[derive(Default)]
pub struct WriteCache {
    places: FxHashMap<Box<str>, usize>,
}

impl WriteCache {
    /// The code of a text that was already written. If it was not, it is from now on.
    pub fn place(&mut self, text: &str) -> Option<usize> {
        if self.places.len() == cache::MAX_ENTRIES {
            self.places.clear();
        }
        let place = self.places.get(text).copied();
        if place.is_none() {
            self.places.insert(text.into(), self.places.len());
        }
        place
    }
}
