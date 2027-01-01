// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Numbers as JavaScript has them.

/// `Math.round`: a half goes up, also below zero.
pub fn round(value: f64) -> f64 {
    let floor = value.floor();
    if value - floor >= 0.5 { floor + 1.0 } else { floor }
}

/// `app.common.math/precision`.
pub fn precision(value: f64, digits: i32) -> f64 {
    let scale = 10_f64.powi(digits);
    round(value * scale) / scale
}

/// `ToInt32`, what a bit operation and `DataView.setInt32` do with a number.
pub fn to_int32(value: f64) -> i32 {
    if value.is_finite() {
        value.trunc().rem_euclid(4_294_967_296.0) as u32 as i32
    } else {
        0
    }
}

/// `parseInt(text, 16)`, which stops at the first thing that is not a digit. Nothing readable is a NaN, that a bit operation takes as 0.
pub fn parse_hex(text: &str) -> f64 {
    text.chars()
        .map_while(|c| c.to_digit(16))
        .fold(0.0, |value, digit| value * 16.0 + f64::from(digit))
}

/// The text of a number: the shortest one that gives it back.
pub fn write_number(value: f64, out: &mut String) {
    if value.fract() == 0.0 && value.abs() < 1e15 {
        out.push_str(itoa(value as i64).as_str());
    } else {
        out.push_str(ryu_js::Buffer::new().format(value));
    }
}

fn itoa(value: i64) -> String {
    value.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(value: f64) -> String {
        let mut out = String::new();
        write_number(value, &mut out);
        out
    }

    #[test]
    fn numbers_are_written_as_javascript_does() {
        let cases = [
            (0.0, "0"),
            (-0.0, "0"),
            (1.0, "1"),
            (-12.5, "-12.5"),
            (0.1 + 0.2, "0.30000000000000004"),
            (1e21, "1e+21"),
            (123_456_789_012_345_680_000.0, "123456789012345680000"),
            (1e-7, "1e-7"),
            (0.000001, "0.000001"),
            (4.999_999_999_999_999, "4.999999999999999"),
        ];
        for (value, expected) in cases {
            assert_eq!(text(value), expected);
        }
    }

    #[test]
    fn a_half_goes_up() {
        assert_eq!(round(2.5), 3.0);
        assert_eq!(round(-2.5), -2.0);
        assert_eq!(round(0.499_999_999_999_999_94), 0.0);
        assert_eq!(precision(0.125, 2), 0.13);
    }

    #[test]
    fn whole_numbers_of_32_bits() {
        assert_eq!(to_int32(4_294_967_295.0), -1);
        assert_eq!(to_int32(-1.5), -1);
        assert_eq!(to_int32(f64::NAN), 0);
        assert_eq!(parse_hex("ff00zz"), 65280.0);
    }
}
