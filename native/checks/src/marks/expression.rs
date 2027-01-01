// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Regular expressions that were written for JavaScript.

use penpot_sync_engine::refused::{Refused, Result};
use regex::Regex;

/// What is a letter, a digit or a space is not the same there as in Rust.
fn translated(written: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    let mut letters = written.chars();
    while let Some(letter) = letters.next() {
        if letter != '\\' {
            inside = if inside { letter != ']' } else { letter == '[' };
            out.push(letter);
            continue;
        }
        match (letters.next(), inside) {
            (Some('d'), true) => out.push_str("0-9"),
            (Some('d'), false) => out.push_str("[0-9]"),
            (Some('w'), true) => out.push_str("0-9A-Za-z_"),
            (Some('w'), false) => out.push_str("[0-9A-Za-z_]"),
            (Some('D'), _) => out.push_str("[^0-9]"),
            (Some('W'), _) => out.push_str("[^0-9A-Za-z_]"),
            (Some('b'), false) => out.push_str("(?-u:\\b)"),
            (Some('/'), _) => out.push('/'),
            (Some(other), _) => out.extend(['\\', other]),
            (None, _) => out.push('\\'),
        }
    }
    out
}

/// One that this program cannot read is refused, and never left out.
pub fn read(written: &str) -> Result<Regex> {
    Regex::new(&translated(written))
        .map_err(|_| Refused::new(format!("the rules of the design have an expression that is not known here: {written}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_digit_is_one_of_ten() {
        assert!(read(r"^a\d[\w-]$").unwrap().is_match("a1-"));
        assert!(!read(r"^\d$").unwrap().is_match("٣"));
        assert!(read("(?=a)b").is_err());
    }
}
