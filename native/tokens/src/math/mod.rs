// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `checkAndEvaluateMath.js` of @tokens-studio/sd-transforms 2.0.3 (MIT): the maths that a text of a token may have.

pub mod calc;
pub mod eval;
mod maths;
mod split;

use penpot_sync_engine::refused::Result;

use crate::js::{Js, number};
use split::split;

/// The units that come after the numbers of a text, each one once.
fn units(text: &str) -> Vec<&str> {
    let bytes = text.as_bytes();
    let run = |from: usize, is: fn(u8) -> bool| bytes[from.min(bytes.len())..].iter().take_while(|b| is(**b)).count();
    let digit: fn(u8) -> bool = |b| b.is_ascii_digit();
    let (mut found, mut at) = (Vec::new(), 0);
    while at < bytes.len() {
        let whole = run(at, digit);
        if whole == 0 {
            at += 1;
            continue;
        }
        let mut end = at + whole;
        if bytes.get(end) == Some(&b'.') {
            end += 1;
            end += run(end, digit);
        }
        let length = run(end, |b| b.is_ascii_alphabetic() || b == b'%');
        if length == 0 {
            at += 1;
            continue;
        }
        let unit = &text[end..end + length];
        if !found.contains(&unit) {
            found.push(unit);
        }
        at = end + length;
    }
    found
}

fn worked_out(text: &str, unit: &str) -> Result<Option<f64>> {
    let whole = number::number(text);
    if !whole.is_nan() {
        return Ok(Some(whole));
    }
    if let Some(value) = eval::evaluate(text)? {
        return Ok(Some(value));
    }
    let unitless;
    let text = if unit.is_empty() || text.contains(['/', '+', '%', '-']) {
        text
    } else {
        unitless = text.replace(unit, "");
        &unitless
    };
    Ok(calc::evaluate(text))
}

fn parse_and_reduce(text: &str) -> Result<Js> {
    if !number::number(text).is_nan() {
        return Ok(text.into());
    }
    let without_px = text.replace("px", "");
    let units = units(&without_px);
    if units.len() > 1 {
        return Ok(text.into());
    }
    let unit = units.first().copied().unwrap_or(if text.contains("px") { "px" } else { "" });
    let Some(value) = worked_out(&without_px, unit)? else {
        return Ok(text.into());
    };
    let value = number::to_four_decimals(value);
    Ok(if unit.is_empty() {
        Js::Number(value)
    } else {
        Js::Text(number::to_text(value) + unit)
    })
}

/// What a text is once its maths are done: a number, a number with its unit, or the same text. Texts of several values are worked out one by one.
pub fn resolve(text: &str) -> Result<Js> {
    let mut parts = split(text).into_iter().map(|part| parse_and_reduce(&part)).collect::<Result<Vec<_>>>()?;
    Ok(if parts.len() == 1 {
        parts.remove(0)
    } else {
        Js::Text(parts.iter().map(Js::to_text).collect::<Vec<_>>().join(" "))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_come_after_numbers() {
        assert_eq!(units("4 * 7rem + 1.5rem"), ["rem"]);
        assert_eq!(units("1a2b"), ["a", "b"]);
        assert_eq!(units("1.2.3em 5"), ["em"]);
        assert!(units("rem 12").is_empty());
    }

    #[test]
    fn maths_of_a_text() {
        let text = |t: &str| Js::from(t);
        for (given, expected) in [
            ("8 / 4 * 7px 8 * 5px 2 * 4px", text("14px 40px 8px")),
            ("12", text("12")),
            ("16 / 2", Js::Number(8.0)),
            ("4 * 7rem", text("28rem")),
            ("10px", text("10px")),
            ("1rem + 2em", text("1rem + 2em")),
            ("Inter", text("Inter")),
            ("50% * 2", text("100%")),
        ] {
            assert_eq!(resolve(given).unwrap(), expected, "{given}");
        }
    }
}
