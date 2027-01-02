// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `unescape`: what a text between quotes says.

use super::Stop;

fn escaped(sign: Option<char>) -> Result<char, Stop> {
    Ok(match sign {
        Some(c @ ('\'' | '"' | '\\' | '/')) => c,
        Some('b') => '\u{8}',
        Some('f') => '\u{c}',
        Some('n') => '\n',
        Some('r') => '\r',
        Some('t') => '\t',
        _ => return Err(Stop::Thrown),
    })
}

pub fn read(text: &[char]) -> Result<String, Stop> {
    let (mut units, mut rest) = (Vec::new(), text);
    let add = |units: &mut Vec<u16>, c: char| units.extend_from_slice(c.encode_utf16(&mut [0; 2]));
    while let [c, after @ ..] = rest {
        rest = after;
        if *c != '\\' {
            add(&mut units, *c);
        } else if after.first() == Some(&'u') {
            let digits: Vec<u32> = after[1..].iter().take(4).filter_map(|c| c.to_digit(16)).collect();
            if digits.len() != 4 {
                return Err(Stop::Thrown);
            }
            units.push(u16::try_from(digits.iter().fold(0, |n, d| n * 16 + d)).map_err(|_| Stop::Thrown)?);
            rest = &after[5..];
        } else {
            add(&mut units, escaped(after.first().copied())?);
            rest = &after[1..];
        }
    }
    String::from_utf16(&units).map_err(|_| Stop::Unported("half of a character"))
}
