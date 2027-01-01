// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `parse-sd-token-general-value` and the ones of each kind of number.

use super::{Error, INVALID, MISSING, Parsed, has_references};
use crate::js::{Js, is_space, number::parse_float};

const TOO_LARGE: Error = "error.token/number-too-large";

/// `parse-token-value`: `^\s*(-?[0-9]+\.?[0-9]*)(px|%)?\s*$`
pub fn read(value: &Js) -> Option<(f64, Option<&'static str>)> {
    let text = match value {
        Js::Number(n) => return Some((*n, None)),
        Js::Text(text) => text.trim_matches(is_space),
        _ => return None,
    };
    let (digits, unit) = match (text.strip_suffix("px"), text.strip_suffix('%')) {
        (Some(digits), _) => (digits, Some("px")),
        (_, Some(digits)) => (digits, Some("%")),
        _ => (text, None),
    };
    let size = digits.strip_prefix('-').unwrap_or(digits);
    let (whole, decimals) = size.split_once('.').unwrap_or((size, ""));
    let only_digits = |text: &str| text.bytes().all(|b| b.is_ascii_digit());
    (!whole.is_empty() && only_digits(whole) && only_digits(decimals)).then(|| (parse_float(digits), unit))
}

fn of(read: (f64, Option<&'static str>)) -> Parsed {
    Parsed {
        unit: read.1,
        ..Parsed::of(read.0)
    }
}

/// More than what a whole number of 32 bits holds.
fn too_large(n: f64) -> bool {
    !(-2_147_483_648.0 < n && n < 2_147_483_647.0)
}

pub fn general(value: &Js) -> Parsed {
    match read(value) {
        Some(read) if !too_large(read.0) => of(read),
        Some(_) => Parsed::error(TOO_LARGE),
        None if has_references(value) => Parsed::error(MISSING),
        None => Parsed::error(INVALID),
    }
}

/// `^-?\d+(\.\d+)?` and then one of `units`, or nothing when there are none.
fn is_written_as(value: &Js, units: &[&str]) -> bool {
    let Js::Text(text) = value else { return false };
    let text = if units.is_empty() {
        Some(text.as_str())
    } else {
        units.iter().find_map(|unit| text.strip_suffix(unit))
    };
    text.is_some_and(|text| {
        let size = text.strip_prefix('-').unwrap_or(text);
        let (whole, decimals) = size.split_once('.').unwrap_or((size, "0"));
        [whole, decimals]
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
    })
}

pub fn number(value: &Js) -> Parsed {
    let is_number = matches!(value, Js::Number(_)) || is_written_as(value, &[]);
    match read(value) {
        Some(read) if too_large(read.0) => Parsed::error(TOO_LARGE),
        Some(read) if is_number => of(read),
        _ if has_references(value) => Parsed::error(MISSING),
        _ if is_written_as(value, &["px", "rem"]) => Parsed::error("error.style-dictionary/value-with-units"),
        _ => Parsed::error(INVALID),
    }
}

fn in_range(value: &Js, is_in: impl Fn(f64) -> bool, out_of_range: Error) -> Parsed {
    match read(value) {
        Some(read) if is_in(read.0) => of(read),
        Some(_) => Parsed::error(out_of_range),
        None if has_references(value) => Parsed::error(MISSING),
        None => Parsed::error(INVALID),
    }
}

pub fn opacity(value: &Js) -> Parsed {
    in_range(value, |n| (0.0..=1.0).contains(&n), "error.style-dictionary/invalid-token-value-opacity")
}

pub fn stroke_width(value: &Js) -> Parsed {
    in_range(value, |n| n >= 0.0, "error.style-dictionary/invalid-token-value-stroke-width")
}

pub fn letter_spacing(value: &Js) -> Parsed {
    let parsed = general(value);
    if parsed.unit == Some("%") {
        Parsed::error("error.style-dictionary/value-with-percent")
    } else {
        parsed
    }
}
