// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What belongs together: two things that one change touches are one group.

use std::hash::Hash;

use rustc_hash::FxHashMap;

pub struct Groups<K>(FxHashMap<K, K>);

impl<K: Copy + Eq + Hash> Groups<K> {
    pub fn of<'a>(together: impl IntoIterator<Item = &'a Vec<K>>) -> Self
    where
        K: 'a,
    {
        let mut groups = Self(FxHashMap::default());
        for keys in together {
            let Some(first) = keys.first() else { continue };
            let root = groups.root(*first);
            groups.0.insert(root, root);
            for key in &keys[1..] {
                let other = groups.root(*key);
                groups.0.insert(other, root);
            }
        }
        groups
    }

    pub fn root(&self, key: K) -> K {
        let mut key = key;
        while let Some(up) = self.0.get(&key).filter(|up| **up != key) {
            key = *up;
        }
        key
    }
}
