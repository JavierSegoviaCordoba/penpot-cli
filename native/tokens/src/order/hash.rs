// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `(hash value)` of `cljs.core` 1.12 for numbers and collections; the engine has the one of texts, keywords and ids.

use penpot_sync_engine::cljs::{Keyword, hash};
use penpot_sync_engine::value::Value;

const SAFE: f64 = 9_007_199_254_740_991.0;

/// `mix-collection-hash`
fn mix(basis: i32, count: usize) -> i32 {
    let k = basis.wrapping_mul(0xcc9e_2d51_u32 as i32).rotate_left(15).wrapping_mul(0x1b87_3593);
    let h = k.rotate_left(13).wrapping_mul(5).wrapping_add(0xe654_6b64_u32 as i32);
    let mut h = (h ^ count as i32) as u32;
    h ^= h >> 16;
    h = h.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 13;
    h = h.wrapping_mul(0xc2b2_ae35);
    (h ^ (h >> 16)) as i32
}

fn ordered(hashes: impl Iterator<Item = Option<i32>>) -> Option<i32> {
    let (mut code, mut count) = (1_i32, 0);
    for hash in hashes {
        code = code.wrapping_mul(31).wrapping_add(hash?);
        count += 1;
    }
    Some(mix(code, count))
}

fn unordered(hashes: impl Iterator<Item = Option<i32>>) -> Option<i32> {
    let (mut code, mut count) = (0_i32, 0);
    for hash in hashes {
        code = code.wrapping_add(hash?);
        count += 1;
    }
    Some(mix(code, count))
}

fn number(n: f64) -> i32 {
    if n.fract() == 0.0 && n.abs() <= SAFE {
        return (n % 2_147_483_647.0) as i32;
    }
    // `hash-double` reads the halves of the number with the bytes the other way round.
    let bytes = n.to_bits().to_le_bytes();
    let half = |at: usize| i32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    half(0) ^ half(4)
}

/// `None` for the kinds that the value of a token does not have.
pub fn of_value(value: &Value) -> Option<i32> {
    Some(match value {
        Value::Nil => 0,
        Value::Bool(b) => {
            if *b {
                1231
            } else {
                1237
            }
        }
        Value::Number(n) if n.is_finite() => number(*n),
        Value::Text(text) => hash::string(text),
        Value::Keyword(keyword) => keyword.hash_code(),
        Value::Uuid(id) => id.hash_code(),
        Value::Vector(items) | Value::List(items) => ordered(items.iter().map(of_value))?,
        Value::Map(map) => unordered(map.iter().map(|(key, value)| ordered([key, value].into_iter().map(of_value))))?,
        _ => return None,
    })
}

/// The hash of a set of keywords.
pub fn of_keywords(keywords: &[Keyword]) -> i32 {
    mix(
        keywords.iter().fold(0_i32, |sum, keyword| sum.wrapping_add(keyword.hash_code())),
        keywords.len(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ones that Clojure has for an empty set and an empty list.
    #[test]
    fn empty_collections() {
        assert_eq!(of_value(&Value::Number(8.0)), Some(8));
        assert_eq!(mix(0, 0), -15_128_758);
        assert_eq!(mix(1, 0), -2_017_569_654);
    }
}
