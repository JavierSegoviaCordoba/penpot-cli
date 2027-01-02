// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The names of the writes: readable and in order, `1224-235901-till-chips`.

use chrono::{DateTime, Local};
use unicode_normalization::UnicodeNormalization as _;

use super::History;

const MOST: usize = 30;

fn slug(name: &str) -> String {
    let mut slug = String::new();
    for letter in name.to_lowercase().nfd() {
        if letter.is_ascii_lowercase() || letter.is_ascii_digit() {
            slug.push(letter);
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.strip_prefix('-').unwrap_or(&slug);
    let slug = slug.strip_suffix('-').unwrap_or(slug);
    slug.chars().take(MOST).collect()
}

impl History {
    /// A name that no write has.
    pub fn new_id(&self, name: &str, now: DateTime<Local>) -> String {
        let base = format!("{}-{}", now.format("%m%d-%H%M%S"), slug(name));
        let is_free = |id: &String| !self.path(&format!("{id}.json")).exists();
        let more = (2..).map(|n| format!("{base}-{n}"));
        std::iter::once(base.clone()).chain(more).find(is_free).unwrap_or(base)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_only_letters_and_numbers() {
        assert_eq!(slug("Till: chips, and more!"), "till-chips-and-more");
        assert_eq!(slug("undo Menú"), "undo-menu");
        assert_eq!(slug(""), "");
        assert_eq!(slug(&"a".repeat(50)).len(), MOST);
    }
}
