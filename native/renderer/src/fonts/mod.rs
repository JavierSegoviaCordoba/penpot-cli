// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Which fonts the texts of a page need, where each one is, and the number by which the renderer knows it. Nothing is asked to a server here.

mod catalog;
mod family;
mod scripts;

pub use catalog::{Catalog, CustomFont};
pub use family::Source;

/// The letters of a font that the renderer is given at once: a file.
/// A font that is not in the list of Google nor in the team.
#[derive(Debug)]
pub struct UnknownFont(pub Box<str>);

impl std::fmt::Display for UnknownFont {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "the font \"{}\" is not known: it is not of Google, or it is one that a team uploaded",
            self.0
        )
    }
}

impl std::error::Error for UnknownFont {}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Face {
    /// As in the text: `gfont-work-sans`, `custom-<id>` or `sourcesanspro`.
    pub font: Box<str>,
    pub weight: u32,
    pub italic: bool,
    pub emoji: bool,
    /// For the letters that the font of a text does not have.
    pub fallback: bool,
}

impl Face {
    fn new(font: &str, weight: u32, italic: bool) -> Self {
        Self {
            font: font.into(),
            weight,
            italic,
            emoji: false,
            fallback: false,
        }
    }

    fn fallback(font: &str, emoji: bool) -> Self {
        Self {
            emoji,
            fallback: true,
            ..Self::new(font, 400, false)
        }
    }

    /// The renderer looks for the font of a letter in the order in which they were given to it, so it is always this one. It is the one of the program in
    /// ClojureScript, that sorts them by their text.
    fn order(&self) -> (&str, String, bool, bool) {
        (&self.font, self.weight.to_string(), self.italic, !self.fallback)
    }
}
