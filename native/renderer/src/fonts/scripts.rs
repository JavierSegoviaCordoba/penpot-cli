// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Which letters a text has, to take the fonts that have them: `collect-used-languages`, `noto-fonts` and `contains-emoji?` of `app.common.fonts`.

type Ranges = &'static [(u32, u32)];

pub const EMOJI_FONT: &str = "gfont-noto-color-emoji";

const EMOJI: Ranges = &[
    (0x2300, 0x23FF),
    (0x2600, 0x27BF),
    (0x2B00, 0x2BFF),
    (0x1F000, 0x1F6FF),
    (0x1F800, 0x1F9FF),
    (0x1FA70, 0x1FBFF),
];

const NOTO: &[(&str, Ranges)] = &[
    ("gfont-noto-sans-jp", &[(0x3040, 0x30FF), (0x31F0, 0x31FF), (0xFF66, 0xFF9F)]),
    ("gfont-noto-sans-sc", &[(0x3400, 0x4DBF), (0x4E00, 0x9FFF)]),
    ("gfont-noto-sans-kr", &[(0xAC00, 0xD7AF)]),
    ("gfont-noto-sans-arabic", &[(0x0600, 0x06FF), (0x0750, 0x077F), (0x0870, 0x08FF)]),
    // Cyrillic, Greek, Devanagari, more of Latin, Vietnamese and the symbols that are letters.
    (
        "gfont-noto-sans",
        &[
            (0x0100, 0x024F),
            (0x0370, 0x052F),
            (0x0900, 0x097F),
            (0x1EA0, 0x1EF9),
            (0x1F00, 0x1FFF),
            (0x2100, 0x214F),
            (0x2DE0, 0x2DFF),
            (0xA640, 0xA69F),
            (0xA8E0, 0xA8FF),
        ],
    ),
    ("gfont-noto-sans-hebrew", &[(0x0590, 0x05FF), (0xFB1D, 0xFB4F)]),
    ("gfont-noto-sans-thai", &[(0x0E00, 0x0E7F)]),
    ("gfont-noto-sans-tamil", &[(0x0B80, 0x0BFF)]),
    ("gfont-noto-sans-armenian", &[(0x0530, 0x058F), (0xFB13, 0xFB17)]),
    ("gfont-noto-sans-bengali", &[(0x0980, 0x09FF)]),
    ("gfont-noto-sans-cherokee", &[(0x13A0, 0x13FF)]),
    ("gfont-noto-sans-ethiopic", &[(0x1200, 0x137F)]),
    ("gfont-noto-sans-georgian", &[(0x10A0, 0x10FF)]),
    ("gfont-noto-sans-gujarati", &[(0x0A80, 0x0AFF)]),
    ("gfont-noto-sans-gurmukhi", &[(0x0A00, 0x0A7F)]),
    ("gfont-noto-sans-khmer", &[(0x1780, 0x17FF), (0x19E0, 0x19FF)]),
    ("gfont-noto-sans-lao", &[(0x0E80, 0x0EFF)]),
    ("gfont-noto-sans-malayalam", &[(0x0D00, 0x0D7F)]),
    ("gfont-noto-sans-myanmar", &[(0x1000, 0x109F), (0xAA60, 0xAA7F)]),
    ("gfont-noto-sans-sinhala", &[(0x0D80, 0x0DFF)]),
    ("gfont-noto-sans-telugu", &[(0x0C00, 0x0C7F)]),
    ("gfont-noto-serif-tibetan", &[(0x0F00, 0x0FFF)]),
    ("gfont-noto-sans-javanese", &[(0xA980, 0xA9DF)]),
    ("gfont-noto-sans-kannada", &[(0x0C80, 0x0CFF)]),
    ("gfont-noto-sans-oriya", &[(0x0B00, 0x0B7F)]),
    ("gfont-noto-sans-mongolian", &[(0x1800, 0x18AF)]),
    ("gfont-noto-sans-syriac", &[(0x0700, 0x074F)]),
    ("gfont-noto-sans-tifinagh", &[(0x2D30, 0x2D7F)]),
    ("gfont-noto-sans-coptic", &[(0x2C80, 0x2CFF)]),
    ("gfont-noto-sans-ol-chiki", &[(0x1C50, 0x1C7F)]),
    ("gfont-noto-sans-vai", &[(0xA500, 0xA63F)]),
    ("gfont-noto-sans-shavian", &[(0x10450, 0x1047F)]),
    ("gfont-noto-sans-osmanya", &[(0x10480, 0x104AF)]),
    ("gfont-noto-sans-runic", &[(0x16A0, 0x16FF)]),
    ("gfont-noto-sans-old-italic", &[(0x10300, 0x1032F)]),
    ("gfont-noto-sans-brahmi", &[(0x11000, 0x1107F)]),
    ("gfont-noto-sans-modi", &[(0x11600, 0x1165F)]),
    ("gfont-noto-sans-sora-sompeng", &[(0x110D0, 0x110FF)]),
    ("gfont-noto-sans-bamum", &[(0xA6A0, 0xA6FF)]),
    ("gfont-noto-sans-meroitic", &[(0x10980, 0x1099F)]),
    ("gfont-noto-sans-symbols", &[(0x2190, 0x23FF), (0x25A0, 0x27BF), (0x2B00, 0x2BFF)]),
    (
        "gfont-noto-sans-symbols-2",
        &[
            (0x2190, 0x23FF),
            (0x25A0, 0x27BF),
            (0x2B00, 0x2BFF),
            (0x1F000, 0x1F0FF),
            (0x1F800, 0x1F8FF),
            (0x1FB00, 0x1FBFF),
        ],
    ),
    ("gfont-noto-music", &[(0x2669, 0x267B), (0x1D100, 0x1D11F)]),
    ("gfont-noto-sans-math", &[(0x2190, 0x22FF), (0x27C0, 0x27FF), (0x2900, 0x2AFF)]),
];

fn has(text: &str, ranges: Ranges) -> bool {
    let inside = |c: u32| ranges.iter().any(|(first, last)| (*first..=*last).contains(&c));
    text.chars().any(|c| c > '\u{ff}' && inside(c as u32))
}

pub fn has_emoji(text: &str) -> bool {
    has(text, EMOJI)
}

/// The fonts, other than the one of emojis, that have letters of a text.
pub fn fonts(text: &str) -> impl Iterator<Item = &'static str> {
    NOTO.iter().filter(|(_, ranges)| has(text, ranges)).map(|(font, _)| *font)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_text_with_its_fonts() {
        let cases: [(&str, &[&str]); 5] = [
            ("Año, 1.234,50 «x»", &[]),
            ("10 €", &[]),
            ("Привет", &["gfont-noto-sans"]),
            ("日本のこと", &["gfont-noto-sans-jp", "gfont-noto-sans-sc"]),
            ("a → b", &["gfont-noto-sans-symbols", "gfont-noto-sans-symbols-2", "gfont-noto-sans-math"]),
        ];
        for (text, expected) in cases {
            assert_eq!(fonts(text).collect::<Vec<_>>(), expected, "{text}");
            assert!(!has_emoji(text));
        }
        assert!(has_emoji("A trip 🚌"));
    }
}
