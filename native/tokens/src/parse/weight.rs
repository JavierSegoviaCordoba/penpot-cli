// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `parse-font-weight` and `valid-font-weight-variant` of common/src/app/common/types/token.cljc.

use crate::js::{is_line_end, is_space};

const NAMES: [(&str, &[&str]); 10] = [
    ("100", &["thin", "hairline"]),
    (
        "200",
        &[
            "ultra light",
            "extralight",
            "extraleicht",
            "extra-light",
            "ultra-light",
            "ultralight",
            "extra light",
        ],
    ),
    ("300", &["light", "leicht"]),
    ("400", &["book", "normal", "buch", "regular"]),
    ("500", &["kräftig", "medium", "kraeftig"]),
    (
        "600",
        &["demi-bold", "halbfett", "demibold", "demi bold", "semibold", "semi bold", "semi-bold"],
    ),
    ("700", &["dreiviertelfett", "bold"]),
    (
        "800",
        &["extrabold", "fett", "extra-bold", "ultrabold", "ultra-bold", "extra bold", "ultra bold"],
    ),
    ("900", &["heavy", "black", "extrafett"]),
    ("950", &["extra-black", "extra black", "ultra-black", "ultra black"]),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Weight {
    pub weight: &'static str,
    pub italic: bool,
}

/// `^(.+?)\s*(italic)?$` in lower case: the weight is at least one letter, so "italic" alone is a weight that does not exist.
pub fn read(text: &str) -> Option<Weight> {
    let text = text.to_lowercase();
    let first = text.chars().next().filter(|c| !is_line_end(*c))?.len_utf8();
    let (variant, italic) = match text.strip_suffix("italic") {
        Some(rest) if rest.len() >= first => (rest, true),
        _ => (text.as_str(), false),
    };
    let end = variant.trim_end_matches(is_space).len().max(first);
    let name = &variant[..end];
    let weight = NAMES
        .iter()
        .find(|(weight, names)| *weight == name || names.contains(&name))
        .map(|(weight, _)| *weight)?;
    Some(Weight { weight, italic })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weights_have_names() {
        let is = |weight, italic| Some(Weight { weight, italic });
        for (text, expected) in [
            ("Bold", is("700", false)),
            ("400 Italic", is("400", true)),
            ("semi boldITALIC", is("600", true)),
            ("italic", None),
            (" bold", None),
            ("", None),
            ("450", None),
        ] {
            assert_eq!(read(text), expected, "{text}");
        }
    }
}
