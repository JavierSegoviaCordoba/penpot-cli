// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What tinycolor2 1.6.0 (MIT) takes as a colour, and how it writes it.

mod bounds;
mod convert;
mod hexrgba;
mod names;
mod read;

pub use hexrgba::hex_inside_rgba;

use penpot_sync_engine::cljs::js::round;

use crate::js::number;

/// The way in which a colour was written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Name,
    Hex,
    Hex8,
    Rgb,
    PercentRgb,
    Hsl,
    Hsv,
}

impl Format {
    pub fn name(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Hex => "hex",
            Self::Hex8 => "hex8",
            Self::Rgb => "rgb",
            Self::PercentRgb => "prgb",
            Self::Hsl => "hsl",
            Self::Hsv => "hsv",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    /// Red, green and blue, from 0 to 255 and not rounded.
    pub parts: [f64; 3],
    pub alpha: f64,
    pub format: Format,
}

impl Color {
    pub fn read(text: &str) -> Option<Self> {
        read::read(text)
    }

    /// As `valid-color` of app.main.data.tinycolor: a colour with the digits of one and without its `#` is not taken.
    pub fn read_valid(text: &str) -> Option<Self> {
        Self::read(text).filter(|color| !matches!(color.format, Format::Hex | Format::Hex8) || text.starts_with('#'))
    }

    pub fn to_hex(self) -> String {
        let [r, g, b] = self.parts.map(|part| round(part) as u8);
        format!("#{r:02x}{g:02x}{b:02x}")
    }

    /// The transform `color/css` of Style Dictionary.
    pub fn to_css(self) -> String {
        if self.alpha == 1.0 {
            return self.to_hex();
        }
        let alpha = if self.format == Format::Hex8 {
            round_hex_alpha(self.alpha)
        } else {
            self.alpha
        };
        let [r, g, b] = self.parts.map(|part| number::to_text(round(part)));
        format!("rgba({r}, {g}, {b}, {})", number::to_text(alpha))
    }
}

/// Two decimals if they give the same one of the 256 steps, and three if not.
fn round_hex_alpha(alpha: f64) -> f64 {
    let step = round(alpha * 255.0);
    let two = round((step * 100.0) / 255.0);
    if round((two * 255.0) / 100.0) == step {
        two / 100.0
    } else {
        round((step * 1000.0) / 255.0) / 1000.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_in_css() {
        for (text, expected) in [
            ("#F80", "#ff8800"),
            (" red ", "#ff0000"),
            ("#00000014", "rgba(0, 0, 0, 0.08)"),
            ("rgba(10, 20, 30, 0.333)", "rgba(10, 20, 30, 0.333)"),
            ("hsl(120, 100%, 25%)", "#008000"),
            ("transparent", "rgba(0, 0, 0, 0)"),
            ("rgb 255 0 0", "#ff0000"),
        ] {
            assert_eq!(Color::read(text).map(Color::to_css).as_deref(), Some(expected), "{text}");
        }
        assert_eq!(Color::read("nothing"), None);
        assert_eq!(Color::read_valid("112233"), None);
    }
}
