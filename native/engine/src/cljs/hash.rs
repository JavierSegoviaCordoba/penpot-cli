// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The hash of ClojureScript, because the order of its big maps and sets is the order of their hashes.
//! From `cljs.core` 1.12: `m3-*`, `hash-string*`, `hash-combine`, `hash-keyword`.

const fn mix_k1(k1: i32) -> i32 {
    k1.wrapping_mul(0xcc9e_2d51_u32 as i32).rotate_left(15).wrapping_mul(0x1b87_3593)
}

const fn mix_h1(h1: i32, k1: i32) -> i32 {
    (h1 ^ k1).rotate_left(13).wrapping_mul(5).wrapping_add(0xe654_6b64_u32 as i32)
}

const fn fmix(h1: i32, len: i32) -> i32 {
    let mut h = (h1 ^ len) as u32;
    h ^= h >> 16;
    h = h.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 13;
    h = h.wrapping_mul(0xc2b2_ae35);
    h ^= h >> 16;
    h as i32
}

const fn hash_int(value: i32) -> i32 {
    if value == 0 { 0 } else { fmix(mix_h1(0, mix_k1(value)), 4) }
}

fn java_hash(text: &str) -> i32 {
    text.encode_utf16().fold(0_i32, |h, c| h.wrapping_mul(31).wrapping_add(i32::from(c)))
}

fn hash_chars(text: &str) -> i32 {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut h1 = 0;
    let (pairs, last) = units.as_chunks::<2>();
    for pair in pairs {
        h1 = mix_h1(h1, mix_k1(i32::from(pair[0]) | (i32::from(pair[1]) << 16)));
    }
    if let [last] = last {
        h1 ^= mix_k1(i32::from(*last));
    }
    fmix(h1, (units.len() as i32).wrapping_mul(2))
}

/// `(hash "text")`, which is also the hash of the uuid that has that text.
pub fn string(text: &str) -> i32 {
    hash_int(java_hash(text))
}

/// `(hash :ns/name)`.
pub fn keyword(full_name: &str) -> i32 {
    let (ns, name) = match full_name.find('/') {
        Some(at) if full_name.len() > 1 => (Some(&full_name[..at]), &full_name[at + 1..]),
        _ => (None, full_name),
    };
    let seed = hash_chars(name);
    let other = ns.map_or(0, java_hash);
    let golden = 0x9e37_79b9_u32 as i32;
    let symbol = seed ^ other.wrapping_add(golden).wrapping_add(seed << 6).wrapping_add(seed >> 2);
    symbol.wrapping_add(golden)
}

/// The place of a hash in a walk of the tree of a `PersistentHashMap`: its groups of 5 bits, the lowest first.
pub fn walk_order(hash: i32) -> u64 {
    let h = u64::from(hash as u32);
    (0..7).fold(0, |order, level| (order << 5) | ((h >> (5 * level)) & 31))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_hashes() {
        assert_eq!(keyword("a"), -2_123_407_586);
        assert_eq!(keyword("b"), 1_482_224_470);
        assert_eq!(string("hello"), 1_715_862_179);
        assert_eq!(string(""), 0);
    }

    #[test]
    fn walk_goes_by_the_lowest_bits_first() {
        assert!(walk_order(0b00001) < walk_order(0b00010));
        assert!(walk_order(0b10_0000) > walk_order(0));
        assert!(walk_order(0b10_0000) < walk_order(1));
    }
}
