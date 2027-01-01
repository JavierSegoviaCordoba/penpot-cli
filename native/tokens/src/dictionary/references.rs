// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `resolveReferencesMap.js` and `resolveMap.js`: `{other.token}` in a value.

use std::collections::HashSet;

use super::{Entry, Places};
use crate::js::{Js, is_space, replace_first};
use crate::unknown::Unknown;

/// `/\{[^}]+\}/g`
fn all(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        loop {
            let from = rest.find('{')?;
            let length = rest[from + 1..].find('}')?;
            let found = &rest[from..from + length + 2];
            rest = &rest[from + if length == 0 { 1 } else { length + 2 }..];
            if length > 0 {
                return Some(found);
            }
        }
    })
}

pub fn in_text(text: &str) -> bool {
    all(text).next().is_some()
}

pub fn any(value: &Js) -> bool {
    match value {
        Js::Text(text) => in_text(text),
        Js::List(items) => items.iter().any(any),
        Js::Object(entries) => entries.iter().any(|(_, value)| any(value)),
        _ => false,
    }
}

/// The tokens that a text refers to, as the entries are called.
pub fn names(text: &str) -> impl Iterator<Item = String> {
    all(text).map(key)
}

fn key(found: &str) -> String {
    format!("{{{}}}", found[1..found.len() - 1].trim_matches(is_space))
}

pub struct Search<'a> {
    pub entries: &'a [Entry],
    pub places: &'a Places,
    /// Tokens that are not ready: a reference to one waits.
    pub ignored: &'a HashSet<String>,
    /// Texts that are part of a circle.
    pub circular: &'a mut HashSet<String>,
}

impl Search<'_> {
    pub fn resolve_inside(&mut self, value: &mut Js, name: &str) -> Result<(), Unknown> {
        let resolved = self.texts(value, &[format!("{{{name}}}")])?;
        if let Some(resolved) = resolved {
            *value = resolved;
        }
        Ok(())
    }

    /// The new value, when `value` is a text with references. Inside of a list or an object they are changed in their place.
    fn texts(&mut self, value: &mut Js, path: &[String]) -> Result<Option<Js>, Unknown> {
        match value {
            Js::Text(text) if in_text(text) => return self.text(text, &mut path.to_vec()).map(Some),
            Js::List(items) => {
                for item in items {
                    if let Some(new) = self.texts(item, &[])? {
                        *item = new;
                    }
                }
            }
            Js::Object(entries) => {
                for (_, item) in entries {
                    if let Some(new) = self.texts(item, &[])? {
                        *item = new;
                    }
                }
            }
            _ => {}
        }
        Ok(None)
    }

    fn text(&mut self, text: &str, path: &mut Vec<String>) -> Result<Js, Unknown> {
        let mut result = Js::from(text);
        for found in all(text) {
            if self.ignored.contains(found) {
                continue;
            }
            path.push(found.into());
            if let Some(given) = self.given(found, path)? {
                result = if result.as_text() == Some(found) {
                    given
                } else {
                    Js::Text(replace_first(&result.to_text(), found, &given.to_text()))
                };
            }
            path.pop();
        }
        Ok(result)
    }

    /// What a reference gives, with its own references done. None when there is no such token, or it goes round in a circle.
    fn given(&mut self, found: &str, path: &mut Vec<String>) -> Result<Option<Js>, Unknown> {
        let entries = self.entries;
        let Some(entry) = self.places.get(&key(found)).map(|i| &entries[*i]) else {
            return Ok(None);
        };
        if let Some(reason) = &entry.refused {
            return Err(Unknown::Token(format!("it refers to {}: {reason}", entry.name)));
        }
        let Js::Text(text) = &entry.value else {
            return Ok(Some(entry.value.clone()));
        };
        if !in_text(text) {
            return Ok(Some(entry.value.clone()));
        }
        if self.circular.contains(text) {
            return Ok(None);
        }
        if let Some(from) = path.iter().position(|step| step == text) {
            self.circular.extend(path[from..].iter().cloned());
            return Ok(None);
        }
        // each step is another token, or one of them came back
        if path.len() > entries.len() + 1 {
            return Err(Unknown::All(format!("the token \"{}\" refers to itself for ever", entry.name)));
        }
        self.text(text, path).map(Some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn references_of_a_text() {
        assert_eq!(all("{a.b} + {c}").collect::<Vec<_>>(), ["{a.b}", "{c}"]);
        assert_eq!(all("{} {a").count(), 0);
        assert_eq!(all("{{a}}").collect::<Vec<_>>(), ["{{a}"]);
    }
}
