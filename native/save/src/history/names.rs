// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The names of the writes: readable and in order, `1224-235901-till-chips`.

use std::fs::{self, OpenOptions};
use std::io::ErrorKind;

use anyhow::{Context, Result};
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
    /// A name that no write has. It is kept for who asks with an empty record, that nobody reads as one: others that start at the same moment get another name.
    pub fn new_id(&self, name: &str, now: DateTime<Local>) -> Result<String> {
        let base = format!("{}-{}", now.format("%m%d-%H%M%S"), slug(name));
        fs::create_dir_all(&self.folder).with_context(|| format!("writing the history, {}", self.folder.display()))?;
        let mut n = 1;
        loop {
            let id = if n == 1 { base.clone() } else { format!("{base}-{n}") };
            let path = self.path(&format!("{id}.json"));
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(_) => return Ok(id),
                // Windows says the second one of a file that is being taken away.
                Err(error) if error.kind() == ErrorKind::AlreadyExists || path.exists() => n += 1,
                Err(error) => return Err(error).with_context(|| format!("writing the history, {}", path.display())),
            }
        }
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

    #[test]
    fn many_that_start_at_the_same_moment_have_a_name_each() {
        let history = History::new(std::env::temp_dir().join(format!("penpot-save-names-{}", std::process::id())));
        let now = Local::now();
        let some = || (0..12).map(|_| history.new_id("update all", now).unwrap()).collect::<Vec<_>>();
        let all: Vec<_> = std::thread::scope(|scope| {
            let threads: Vec<_> = (0..8).map(|_| scope.spawn(some)).collect();
            threads.into_iter().flat_map(|thread| thread.join().unwrap()).collect()
        });
        let different: std::collections::HashSet<_> = all.iter().collect();
        assert_eq!((all.len(), different.len()), (96, 96));
        assert!(history.records().is_empty(), "a name that is kept is no write");
        fs::remove_dir_all(&history.folder).unwrap();
    }
}
