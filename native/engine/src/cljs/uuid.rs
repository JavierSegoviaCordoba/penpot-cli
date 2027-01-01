// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Ids. Each one is kept once in a table of the program, and what goes around is its place there: 4 bytes, and as fast to compare as a number.

use std::num::NonZeroU32;
use std::sync::{LazyLock, RwLock};

use hashbrown::HashTable;
use rustc_hash::FxBuildHasher;
use std::hash::BuildHasher;

use super::hash;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Uuid(NonZeroU32);

#[derive(Default)]
struct Table {
    ids: Vec<u128>,
    places: HashTable<u32>,
}

static TABLE: LazyLock<RwLock<Table>> = LazyLock::new(|| {
    let mut table = Table::default();
    table.add(0);
    RwLock::new(table)
});

fn hash_of(id: u128) -> u64 {
    FxBuildHasher.hash_one(id)
}

impl Table {
    fn find(&self, id: u128) -> Option<u32> {
        self.places.find(hash_of(id), |place| self.ids[*place as usize] == id).copied()
    }

    fn add(&mut self, id: u128) -> u32 {
        let place = self.ids.len() as u32;
        self.ids.push(id);
        let Self { ids, places } = self;
        places.insert_unique(hash_of(id), place, |place| hash_of(ids[*place as usize]));
        place
    }
}

impl Uuid {
    /// `app.common.uuid/zero`: the id of the root of a page.
    pub const ZERO: Self = Self(NonZeroU32::MIN);

    /// Only the text that `to_string` gives back: anything else would be lost when it is written.
    pub fn parse(text: &str) -> Option<Self> {
        let bytes = text.as_bytes();
        if bytes.len() != 36 {
            return None;
        }
        let mut value: u128 = 0;
        for (at, byte) in bytes.iter().enumerate() {
            let digit = match (at, byte) {
                (8 | 13 | 18 | 23, b'-') => continue,
                (8 | 13 | 18 | 23, _) => return None,
                (_, b'0'..=b'9') => byte - b'0',
                (_, b'a'..=b'f') => byte - b'a' + 10,
                _ => return None,
            };
            value = (value << 4) | u128::from(digit);
        }
        Some(Self::from_u128(value))
    }

    pub fn from_u128(id: u128) -> Self {
        let found = TABLE.read().expect("ids").find(id);
        let place = found.unwrap_or_else(|| {
            let mut table = TABLE.write().expect("ids");
            table.find(id).unwrap_or_else(|| table.add(id))
        });
        Self(NonZeroU32::MIN.saturating_add(place))
    }

    /// The n-th new id, as the cases of the oracle number them.
    pub fn numbered(n: u64) -> Self {
        Self::from_u128(0xffff_ffff_ffff_8fff_8fff_0000_0000_0000 | u128::from(n))
    }

    pub fn as_u128(self) -> u128 {
        TABLE.read().expect("ids").ids[self.0.get() as usize - 1]
    }

    pub fn hash_code(self) -> i32 {
        hash::string(&self.to_string())
    }
}

impl std::fmt::Display for Uuid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let id = self.as_u128();
        let (a, b, c, d, e) = (
            id >> 96,
            (id >> 80) & 0xffff,
            (id >> 64) & 0xffff,
            (id >> 48) & 0xffff,
            id & 0xffff_ffff_ffff,
        );
        write!(f, "{a:08x}-{b:04x}-{c:04x}-{d:04x}-{e:012x}")
    }
}

impl std::fmt::Debug for Uuid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_goes_and_comes_back() {
        let text = "01234567-89ab-cdef-8123-456789abcdef";
        assert_eq!(Uuid::parse(text).unwrap().to_string(), text);
        assert_eq!(Uuid::parse("01234567-89ab-cdef-8123-456789abcde"), None);
        assert_eq!(Uuid::parse("01234567-89AB-cdef-8123-456789abcdef"), None);
        assert_eq!(Uuid::numbered(1).to_string(), "ffffffff-ffff-8fff-8fff-000000000001");
        assert_eq!(Uuid::ZERO.to_string(), "00000000-0000-0000-0000-000000000000");
        assert_eq!(Uuid::from_u128(0), Uuid::ZERO);
    }

    #[test]
    fn an_id_is_small() {
        assert_eq!(size_of::<Option<Uuid>>(), 4);
    }
}
