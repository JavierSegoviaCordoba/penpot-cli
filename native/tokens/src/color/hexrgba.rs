// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `transformHEXRGBa.js` of @tokens-studio/sd-transforms: `rgba(#ffffff, 0.5)` is `rgba(255, 255, 255, 0.5)`.

use crate::js::{is_line_end, is_space, number};

/// `\d*(\.\d*|%)*`
fn alpha_length(text: &str) -> usize {
    text.bytes()
        .take_while(|b| b.is_ascii_digit() || matches!(b, b'.' | b'%'))
        .count()
        .min(after_percent(text))
}

/// A digit cannot come right after a `%`.
fn after_percent(text: &str) -> usize {
    text.as_bytes()
        .windows(2)
        .position(|pair| pair[0] == b'%' && pair[1].is_ascii_digit())
        .map_or(usize::MAX, |at| at + 1)
}

/// As colorjs.io 0.5.2 reads a hex colour and it is then written.
fn parts(hex: &str) -> Option<String> {
    let digits = hex.strip_prefix('#')?;
    if !matches!(digits.len(), 3 | 4 | 6 | 8) || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let pairs: Vec<String> = if digits.len() < 5 {
        digits.chars().map(|c| format!("{c}{c}")).collect()
    } else {
        (0..3).map(|i| digits[i * 2..i * 2 + 2].into()).collect()
    };
    let part = |pair: &String| number::to_text(penpot_sync_engine::cljs::js::parse_hex(pair) / 255.0 * 255.0);
    Some(pairs.iter().take(3).map(part).collect::<Vec<_>>().join(", "))
}

/// What is taken from `rgba(` on: the hex colour, the alpha and how long it all is.
fn found(text: &str) -> Option<(&str, &str, usize)> {
    let spaces = |at: usize| text[at..].chars().take_while(|c| is_space(*c)).map(char::len_utf8).sum::<usize>();
    let start = "rgba(".len() + spaces("rgba(".len());
    if !text[start..].starts_with('#') {
        return None;
    }
    // the shortest text after the `#` that lets the rest be there
    let mut ends = text[start + 1..]
        .char_indices()
        .map(|(i, c)| (start + 1 + i, c))
        .take_while(|(_, c)| !is_line_end(*c))
        .map(|(i, c)| i + c.len_utf8());
    ends.find_map(|end| {
        let comma = end + spaces(end);
        let alpha = text[comma..].strip_prefix(',').map(|_| comma + 1 + spaces(comma + 1))?;
        let alpha_end = alpha + alpha_length(&text[alpha..]);
        let close = alpha_end + spaces(alpha_end);
        text[close..]
            .starts_with(')')
            .then(|| (&text[start..end], &text[alpha..alpha_end], close + 1))
    })
}

pub fn hex_inside_rgba(text: &str) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some(at) = rest.find("rgba(") {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let length = match found(rest) {
            Some((hex, alpha, length)) => {
                match parts(hex) {
                    Some(parts) => out.push_str(&format!("rgba({parts}, {alpha})")),
                    None => out.push_str(&rest[..length]),
                }
                length
            }
            None => {
                out.push_str("rgba(");
                "rgba(".len()
            }
        };
        rest = &rest[length..];
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hex_colour_inside_of_rgba() {
        assert_eq!(hex_inside_rgba("rgba(#ffffff, 0.5)"), "rgba(255, 255, 255, 0.5)");
        assert_eq!(hex_inside_rgba("1px rgba( #f00 ,50%) x"), "1px rgba(255, 0, 0, 50%) x");
        assert_eq!(hex_inside_rgba("rgba(1, 2, 3, 0.5) rgba(#zzz, 1)"), "rgba(1, 2, 3, 0.5) rgba(#zzz, 1)");
    }
}
