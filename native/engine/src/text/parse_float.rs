// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `app.common.data/parse-double`, which is `parseFloat` of JavaScript with nil in the place of NaN.

/// The number at the beginning of a text, whatever is after it. None when there is no number.
pub fn parse_float(text: &str) -> Option<f64> {
    let text = text.trim_start_matches(is_space);
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
    let sign = if text.starts_with('-') { -1.0 } else { 1.0 };
    if unsigned.starts_with("Infinity") {
        return Some(sign * f64::INFINITY);
    }
    let whole = digits(unsigned);
    let decimals = unsigned[whole..].strip_prefix('.').map(digits);
    if whole + decimals.unwrap_or(0) == 0 {
        return None;
    }
    let mut end = whole + decimals.map_or(0, |decimals| decimals + 1);
    if let Some(rest) = unsigned[end..].strip_prefix(['e', 'E']) {
        let power = rest.strip_prefix(['+', '-']).unwrap_or(rest);
        if digits(power) > 0 {
            end += 1 + (rest.len() - power.len()) + digits(power);
        }
    }
    unsigned[..end].parse::<f64>().ok().map(|number| sign * number)
}

fn digits(text: &str) -> usize {
    text.bytes().take_while(u8::is_ascii_digit).count()
}

/// `WhiteSpace` and `LineTerminator` of ECMAScript.
fn is_space(c: char) -> bool {
    c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_javascript_reads_them() {
        let cases = [
            ("14", Some(14.0)),
            (" \u{a0}\u{feff}1.5px", Some(1.5)),
            ("-.5", Some(-0.5)),
            ("+3.", Some(3.0)),
            ("1e", Some(1.0)),
            ("1e+", Some(1.0)),
            ("1e-2x", Some(0.01)),
            ("1.2.3", Some(1.2)),
            ("-Infinityx", Some(f64::NEG_INFINITY)),
            ("0x10", Some(0.0)),
            ("", None),
            (".", None),
            ("-", None),
            ("e5", None),
            ("infinity", None),
            ("\u{85}1", None),
            ("bold", None),
        ];
        for (text, expected) in cases {
            assert_eq!(parse_float(text), expected, "{text:?}");
        }
    }
}
