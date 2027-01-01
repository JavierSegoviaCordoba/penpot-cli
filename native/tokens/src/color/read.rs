// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `stringInputToObject` and `inputToRGB`: the texts that are a colour. It takes many that CSS does not.

use penpot_sync_engine::cljs::js::{parse_hex, round};

use super::bounds::Part;
use super::{Color, Format, convert, names};
use crate::js::is_space;

/// The bytes of a number of CSS with its sign and its `%`. First the one with decimals, then the whole one.
fn unit_length(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let digits = |from: usize| bytes[from.min(bytes.len())..].iter().take_while(|b| b.is_ascii_digit()).count();
    let sign = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    let whole = digits(sign);
    let mut end = sign + whole;
    let decimals = if bytes.get(end) == Some(&b'.') { digits(end + 1) } else { 0 };
    if decimals > 0 {
        end += 1 + decimals;
    } else if whole == 0 {
        return None;
    }
    Some(end + usize::from(bytes.get(end) == Some(&b'%')))
}

/// What can be between the name and the first number, or between two numbers.
fn separator_length(text: &str, sign: char) -> usize {
    text.chars()
        .take_while(|c| is_space(*c) || *c == '|' || *c == sign)
        .map(char::len_utf8)
        .sum()
}

/// The numbers after the name: `count` of them, each one with something before it. The regular expression goes back when it took too much,
/// but a number that is cut leaves no separator for the next one.
fn numbers(mut text: &str, count: usize) -> Option<Vec<Part>> {
    let mut parts = Vec::new();
    for i in 0..count {
        let separator = separator_length(text, if i == 0 { '(' } else { ',' });
        if separator == 0 {
            return None;
        }
        text = &text[separator..];
        let length = unit_length(text)?;
        parts.push(Part::Text(text[..length].into()));
        text = &text[length..];
    }
    Some(parts)
}

/// The first place of the text where the function is, with what it takes.
fn function(text: &str, name: &str, count: usize) -> Option<Vec<Part>> {
    text.match_indices(name).find_map(|(at, _)| numbers(&text[at + name.len()..], count))
}

fn hex(text: &str, named: bool) -> Option<Color> {
    let digits = text.strip_prefix('#').unwrap_or(text);
    if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let pairs: Vec<f64> = match digits.len() {
        6 | 8 => (0..digits.len() / 2).map(|i| parse_hex(&digits[i * 2..i * 2 + 2])).collect(),
        3 | 4 => digits.chars().map(|c| parse_hex(&format!("{c}{c}"))).collect(),
        _ => return None,
    };
    let format = match (named, pairs.len()) {
        (true, _) => Format::Name,
        (_, 4) => Format::Hex8,
        _ => Format::Hex,
    };
    let parts = convert::rgb(&Part::Number(pairs[0]), &Part::Number(pairs[1]), &Part::Number(pairs[2]));
    Some(color(parts, pairs.get(3).map_or(1.0, |a| a / 255.0), format))
}

fn color(parts: [f64; 3], alpha: f64, format: Format) -> Color {
    let part = |n: f64| {
        let n = n.clamp(0.0, 255.0);
        if n < 1.0 { round(n) } else { n }
    };
    Color {
        parts: parts.map(part),
        alpha,
        format,
    }
}

pub fn read(text: &str) -> Option<Color> {
    let text = text.trim_matches(is_space).to_lowercase();
    if text == "transparent" {
        return Some(color([0.0; 3], 0.0, Format::Name));
    }
    if let Some(hex_of_name) = names::hex_of(&text) {
        return hex(hex_of_name, true);
    }
    let alpha = |parts: &[Part]| parts.get(3).map_or(1.0, Part::alpha);
    let wanted = [("rgb", 3), ("rgba", 4), ("hsl", 3), ("hsla", 4), ("hsv", 3), ("hsva", 4)];
    let Some((name, parts)) = wanted.iter().find_map(|(name, count)| Some((*name, function(&text, name, *count)?))) else {
        return hex(&text, false);
    };
    let [a, b, c, ..] = parts.as_slice() else { return None };
    Some(match &name[..3] {
        "rgb" => {
            let percent = matches!(a, Part::Text(text) if text.ends_with('%'));
            color(
                convert::rgb(a, b, c),
                alpha(&parts),
                if percent { Format::PercentRgb } else { Format::Rgb },
            )
        }
        "hsl" => color(
            convert::hsl(a, &b.clone().of_hundred(), &c.clone().of_hundred()),
            alpha(&parts),
            Format::Hsl,
        ),
        _ => color(
            convert::hsv(a, &b.clone().of_hundred(), &c.clone().of_hundred()),
            alpha(&parts),
            Format::Hsv,
        ),
    })
}
