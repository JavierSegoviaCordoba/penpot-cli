// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The rules of the codes that stand for a text already said, from `com.cognitect.transit.caching`.

/// Two digits of base 44.
pub const MAX_ENTRIES: usize = DIGITS * DIGITS;
const DIGITS: usize = 44;
const FIRST_DIGIT: u8 = 48;
const MIN_LENGTH: usize = 3;

pub fn is_cacheable(text: &str, as_key: bool) -> bool {
    let long = text.len() > MIN_LENGTH && (text.is_ascii() || text.encode_utf16().count() > MIN_LENGTH);
    long && (as_key || matches!(text.as_bytes(), [b'~', b':' | b'$' | b'#', ..]))
}

pub fn is_code(text: &str) -> bool {
    matches!(text.as_bytes(), [b'^', second, ..] if *second != b' ')
}

pub fn code(place: usize, out: &mut String) {
    out.push('^');
    if place >= DIGITS {
        out.push(char::from((place / DIGITS) as u8 + FIRST_DIGIT));
    }
    out.push(char::from((place % DIGITS) as u8 + FIRST_DIGIT));
}

pub fn place(code: &str) -> Option<usize> {
    let digit = |byte: u8| byte.checked_sub(FIRST_DIGIT).map(usize::from);
    match code.as_bytes() {
        [_, low] => digit(*low),
        [_, high, low] => Some(digit(*high)? * DIGITS + digit(*low)?),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_place_has_its_code() {
        for at in 0..MAX_ENTRIES {
            let mut text = String::new();
            code(at, &mut text);
            assert!(is_code(&text));
            assert_eq!(place(&text), Some(at));
        }
    }

    #[test]
    fn what_is_kept() {
        assert!(is_cacheable("~:id1", false));
        assert!(!is_cacheable("~:i", true));
        assert!(!is_cacheable("name", false));
        assert!(is_cacheable("name", true));
        assert!(!is_cacheable("~uabc", false));
        assert!(!is_cacheable("ñññ", true));
    }
}
