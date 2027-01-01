// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A set of attributes that is walked as the `#{}` of ClojureScript.

use penpot_sync_engine::cljs::Keyword;
use penpot_sync_engine::value::ordered;

use super::{SMALL, of_keywords};

#[derive(Clone, Debug, Default)]
pub struct Attributes {
    keys: Vec<Keyword>,
    hashed: bool,
}

impl Attributes {
    pub fn add(&mut self, key: Keyword) {
        if !self.has(key) {
            self.keys.push(key);
            self.hashed |= self.keys.len() > SMALL;
        }
    }

    pub fn has(&self, key: Keyword) -> bool {
        self.keys.contains(&key)
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    pub fn has_any(&self, keys: &[Keyword]) -> bool {
        keys.iter().any(|key| self.has(*key))
    }

    /// The ones that are, and the ones that are not, among `keys`. What is taken away does not change the order of the rest.
    pub fn split(&self, keys: &[Keyword]) -> (Self, Self) {
        let (inside, outside) = self.keys.iter().partition(|key| keys.contains(key));
        let set = |keys| Self { keys, hashed: self.hashed };
        (set(inside), set(outside))
    }

    pub fn walk(&self) -> Vec<Keyword> {
        ordered(self.keys.iter().copied(), self.hashed, |key| Some(key.hash_code())).unwrap_or_default()
    }

    /// The same for two sets that are equal, whatever their order.
    pub fn sorted(&self) -> Vec<Keyword> {
        let mut keys = self.keys.clone();
        keys.sort_unstable();
        keys
    }

    pub fn hash_code(&self) -> i32 {
        of_keywords(&self.keys)
    }
}
