// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What JavaScript does with numbers and texts: the libraries that Penpot gives its tokens to are written in it.

pub mod number;
mod value;

pub use value::Js;

/// The spaces of `\s` and of `trim`.
pub fn is_space(c: char) -> bool {
    matches!(c, '\t'..='\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}')
}

/// What `.` of a regular expression does not take.
pub fn is_line_end(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// `text.replace(from, to)` with texts: only the first one, and with the signs that `to` may have.
pub fn replace_first(text: &str, from: &str, to: &str) -> String {
    let Some(at) = text.find(from) else { return text.into() };
    let (before, after) = (&text[..at], &text[at + from.len()..]);
    let mut out = String::from(before);
    let mut rest = to;
    while let Some(sign) = rest.find('$') {
        out.push_str(&rest[..sign]);
        let (given, taken) = match rest[sign + 1..].chars().next() {
            Some('$') => ("$", 2),
            Some('&') => (from, 2),
            Some('`') => (before, 2),
            Some('\'') => (after, 2),
            _ => ("$", 1),
        };
        out.push_str(given);
        rest = &rest[sign + taken..];
    }
    out + rest + after
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_replacement_has_signs() {
        assert_eq!(replace_first("a + b + a", "a", "c"), "c + b + a");
        assert_eq!(replace_first("x-y", "-", "$$$&$`$'$1$"), "x$-xy$1$y");
        assert_eq!(replace_first("x", "y", "z"), "x");
    }
}
