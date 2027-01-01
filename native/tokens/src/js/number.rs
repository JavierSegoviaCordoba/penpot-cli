// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Numbers from texts and texts from numbers, as JavaScript does.

use penpot_sync_engine::cljs::js::write_number;

use super::is_space;

pub fn to_text(value: f64) -> String {
    if value.is_finite() {
        let mut out = String::new();
        write_number(value, &mut out);
        out
    } else if value.is_nan() {
        "NaN".into()
    } else if value > 0.0 {
        "Infinity".into()
    } else {
        "-Infinity".into()
    }
}

/// How many bytes of the start of a text are a decimal number, with its sign.
fn decimal_length(text: &str) -> usize {
    let bytes = text.as_bytes();
    let digits = |from: usize| bytes[from..].iter().take_while(|b| b.is_ascii_digit()).count();
    let start = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    if text[start..].starts_with("Infinity") {
        return start + 8;
    }
    let whole = digits(start);
    let mut end = start + whole;
    if bytes.get(end) == Some(&b'.') {
        let decimals = digits(end + 1);
        if whole + decimals == 0 {
            return 0;
        }
        end += 1 + decimals;
    } else if whole == 0 {
        return 0;
    }
    if matches!(bytes.get(end), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(bytes.get(end + 1), Some(b'+' | b'-')));
        let exponent = digits(end + 1 + sign);
        if exponent > 0 {
            end += 1 + sign + exponent;
        }
    }
    end
}

fn decimal(text: &str) -> f64 {
    text.parse().unwrap_or(f64::NAN)
}

/// `Number(text)`: all of it has to be a number, and nothing is zero.
pub fn number(text: &str) -> f64 {
    let text = text.trim_matches(is_space);
    if text.is_empty() {
        return 0.0;
    }
    let radix = match text.get(..2) {
        Some("0x" | "0X") => 16,
        Some("0o" | "0O") => 8,
        Some("0b" | "0B") => 2,
        _ => return if decimal_length(text) == text.len() { decimal(text) } else { f64::NAN },
    };
    let digits = &text[2..];
    if digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
        return f64::NAN;
    }
    digits
        .chars()
        .filter_map(|c| c.to_digit(radix))
        .fold(0.0, |n, d| n * f64::from(radix) + f64::from(d))
}

/// `parseFloat(text)`: the number that it begins with.
pub fn parse_float(text: &str) -> f64 {
    let text = text.trim_start_matches(is_space);
    match decimal_length(text) {
        0 => f64::NAN,
        length => decimal(&text[..length]),
    }
}

/// `Number(value.toFixed(4))`. Of two that are as near, the one that is farther from zero.
pub fn to_four_decimals(value: f64) -> f64 {
    if !value.is_finite() || value.abs() >= 1e21 {
        return value;
    }
    let size = value.abs();
    let thirty_seconds = size * 32.0;
    let half = thirty_seconds < 1e12 && thirty_seconds.fract() == 0.0 && thirty_seconds % 2.0 == 1.0;
    let rounded = if half {
        ((size * 10_000.0).floor() + 1.0) / 10_000.0
    } else {
        decimal(&format!("{size:.4}"))
    };
    // `-0.00001.toFixed(4)` is "-0.0000", and its number is -0
    if value.is_sign_negative() && value != 0.0 { -rounded } else { rounded }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_a_number_only_as_a_whole() {
        for (text, expected) in [
            ("", 0.0),
            (" 12 ", 12.0),
            ("5.", 5.0),
            (".5", 0.5),
            ("+1e3", 1000.0),
            ("0x1F", 31.0),
            ("0b11", 3.0),
            ("-Infinity", f64::NEG_INFINITY),
        ] {
            assert_eq!(number(text), expected, "{text}");
        }
        for text in [".", "1 2", "1px", "inf", "nan", "0x", "1e", "-0x1", "1_0", "--1"] {
            assert!(number(text).is_nan(), "{text}");
        }
    }

    #[test]
    fn a_text_begins_with_a_number() {
        for (text, expected) in [("12px", 12.0), (" 1.5e2x", 150.0), ("1e", 1.0), ("-.5", -0.5), ("3.", 3.0)] {
            assert_eq!(parse_float(text), expected, "{text}");
        }
        assert!(parse_float("px").is_nan());
    }

    #[test]
    fn four_decimals() {
        for (value, expected) in [
            (0.03125, 0.0313),
            (-0.03125, -0.0313),
            (0.09375, 0.0938),
            (1.0 / 3.0, 0.3333),
            (1.00005, 1.0001),
            (2.5, 2.5),
            (1e22, 1e22),
        ] {
            assert_eq!(to_four_decimals(value), expected, "{value}");
        }
    }
}
