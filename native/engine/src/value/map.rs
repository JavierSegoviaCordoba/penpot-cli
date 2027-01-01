// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A map that remembers the order in which its keys came, and can say the order in which ClojureScript walks it.

use std::hash::{BuildHasher, Hash, Hasher};

use hashbrown::HashTable;
use rustc_hash::FxBuildHasher;

use super::{NIL, Value};
use crate::cljs::{Keyword, hash};

/// From here on a lookup goes through an index.
const INDEXED_FROM: usize = 16;
/// `PersistentArrayMap.HASHMAP-THRESHOLD`: a bigger map walks its keys by hash, and it goes on so if it gets smaller.
const ARRAY_MAP_MAX: usize = 8;

#[derive(Clone, Debug, Default)]
pub struct Map {
    entries: Vec<(Value, Value)>,
    index: Option<Box<HashTable<u32>>>,
    hashed: bool,
}

impl Map {
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            entries: Vec::with_capacity(capacity),
            ..Self::default()
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether ClojureScript has it as a hash map, which is what it does over 8 entries. It decides the order of its comparisons.
    pub fn is_hashed(&self) -> bool {
        self.hashed
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The entries in the order in which they came.
    pub fn iter(&self) -> std::slice::Iter<'_, (Value, Value)> {
        self.entries.iter()
    }

    pub fn get(&self, key: impl Into<Value>) -> &Value {
        self.find(&key.into()).unwrap_or(&NIL)
    }

    /// `None` when the key is not there, which is not the same as being there with a nil.
    pub fn find(&self, key: &Value) -> Option<&Value> {
        self.place(key).map(|at| &self.entries[at].1)
    }

    fn place(&self, key: &Value) -> Option<usize> {
        match &self.index {
            Some(index) => index.find(hash_of(key), |at| self.entries[*at as usize].0 == *key).map(|at| *at as usize),
            None => self.entries.iter().position(|(k, _)| k == key),
        }
    }

    pub fn insert(&mut self, key: Value, value: Value) {
        if let Some(at) = self.place(&key) {
            self.entries[at].1 = value;
            return;
        }
        if let Some(index) = &mut self.index {
            let entries = &self.entries;
            index.insert_unique(hash_of(&key), entries.len() as u32, |at| hash_of(&entries[*at as usize].0));
        }
        self.entries.push((key, value));
        self.hashed |= self.entries.len() > ARRAY_MAP_MAX;
        if self.index.is_none() && self.entries.len() > INDEXED_FROM {
            self.build_index();
        }
    }

    pub fn remove(&mut self, key: &Value) {
        if let Some(at) = self.place(key) {
            self.entries.remove(at);
            if self.index.is_some() {
                self.build_index();
            }
        }
    }

    /// Gives back the room that is not used.
    pub fn shrink(&mut self) {
        self.entries.shrink_to_fit();
    }

    fn build_index(&mut self) {
        let mut index = HashTable::with_capacity(self.entries.len());
        for (at, (key, _)) in self.entries.iter().enumerate() {
            index.insert_unique(hash_of(key), at as u32, |at| hash_of(&self.entries[*at as usize].0));
        }
        self.index = Some(Box::new(index));
    }

    /// The entries in the order of `seq`. `None` when a key is of a kind whose hash is not known here.
    pub fn walk(&self) -> Option<Vec<&(Value, Value)>> {
        ordered(self.entries.iter(), self.hashed, |(key, _)| key_hash(key))
    }
}

/// Puts things as ClojureScript walks a map of them: as they came when it is small, by the tree of hashes when not.
/// Two keys with the same hash stay as they came.
pub fn ordered<T>(items: impl Iterator<Item = T>, hashed: bool, hash_of: impl Fn(&T) -> Option<i32>) -> Option<Vec<T>> {
    if !hashed {
        return Some(items.collect());
    }
    let mut keyed = items
        .map(|item| Some((hash::walk_order(hash_of(&item)?), item)))
        .collect::<Option<Vec<_>>>()?;
    keyed.sort_by_key(|(order, _)| *order);
    Some(keyed.into_iter().map(|(_, item)| item).collect())
}

fn key_hash(key: &Value) -> Option<i32> {
    match key {
        Value::Keyword(keyword) => Some(keyword.hash_code()),
        Value::Uuid(id) => Some(id.hash_code()),
        Value::Text(text) => Some(hash::string(text)),
        _ => None,
    }
}

impl FromIterator<(Value, Value)> for Map {
    fn from_iter<I: IntoIterator<Item = (Value, Value)>>(entries: I) -> Self {
        let mut map = Self::default();
        for (key, value) in entries {
            map.insert(key, value);
        }
        map
    }
}

impl PartialEq for Map {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
            || (self.len() == other.len() && self.iter().all(|(key, value)| other.find(key).is_some_and(|found| found == value)))
    }
}

impl Map {
    pub fn set(&mut self, key: Keyword, value: impl Into<Value>) {
        self.insert(Value::Keyword(key), value.into());
    }
}

/// Two keys that are equal have the same one. The kinds that are seldom a key share theirs.
fn hash_of(key: &Value) -> u64 {
    let mut state = FxBuildHasher.build_hasher();
    match key {
        Value::Keyword(keyword) => keyword.hash(&mut state),
        Value::Uuid(id) => id.hash(&mut state),
        Value::Text(text) => text.hash(&mut state),
        Value::Number(number) => (number + 0.0).to_bits().hash(&mut state),
        _ => {}
    }
    state.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cljs::Uuid;

    fn of_ids(count: u64) -> Map {
        (1..=count).map(|n| (Value::Uuid(Uuid::numbered(n)), Value::from(n as f64))).collect()
    }

    fn walked(map: &Map) -> Vec<f64> {
        map.walk().unwrap().iter().map(|(_, value)| value.as_number().unwrap()).collect()
    }

    #[test]
    fn a_small_map_is_walked_as_it_came() {
        assert_eq!(walked(&of_ids(8)), [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]);
    }

    #[test]
    fn a_big_one_by_hash_also_after_getting_small() {
        let mut map = of_ids(9);
        assert_ne!(walked(&map), (1..=9).map(f64::from).collect::<Vec<_>>());
        let order = walked(&map);
        map.remove(&Value::Uuid(Uuid::numbered(9)));
        assert_eq!(walked(&map), order.into_iter().filter(|n| *n != 9.0).collect::<Vec<_>>());
    }

    #[test]
    fn every_key_is_found_whatever_the_size() {
        for size in [1, 16, 17, 100] {
            let mut map = of_ids(size);
            map.remove(&Value::Uuid(Uuid::numbered(1)));
            map.insert(Value::Uuid(Uuid::numbered(size + 1)), Value::from(0.0));
            assert_eq!(map.len() as u64, size);
            assert!(map.get(Uuid::numbered(1)).is_nil());
            assert_eq!(map.get(Uuid::numbered(size + 1)), &Value::from(0.0));
            assert!((2..=size).all(|n| *map.get(Uuid::numbered(n)) == Value::from(n as f64)));
        }
    }

    #[test]
    fn equal_whatever_the_order() {
        let mut turned = Map::default();
        for (key, value) in of_ids(20).iter().rev() {
            turned.insert(key.clone(), value.clone());
        }
        assert_eq!(of_ids(20), turned);
        assert_ne!(of_ids(20), of_ids(19));
    }
}
