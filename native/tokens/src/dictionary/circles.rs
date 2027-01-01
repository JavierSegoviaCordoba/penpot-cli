// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Tokens that refer to themselves through others. Style Dictionary only sees it when each one of the circle is a reference and nothing else. With
//! something more (`{a} + 1`, a list, an object) it goes round for ever or not by the order of the tokens, so here it is never done.

use std::collections::HashSet;

use super::{Entry, Places, references};
use crate::js::Js;

fn next(value: &Js, places: &Places, out: &mut Vec<usize>) {
    match value {
        Js::Text(text) => out.extend(references::names(text).filter_map(|name| places.get(&name))),
        Js::List(items) => items.iter().for_each(|item| next(item, places, out)),
        Js::Object(parts) => parts.iter().for_each(|(_, part)| next(part, places, out)),
        _ => {}
    }
}

fn is_only_a_reference(value: &Js, places: &Places) -> bool {
    value.as_text().is_some_and(|text| places.contains_key(text))
}

/// An entry that is one of the things that it refers to, and that is more than a reference.
pub fn endless<'a>(entries: &'a [Entry], places: &Places) -> Option<&'a Entry> {
    let comes_back = |from: usize| {
        let (mut seen, mut left) = (HashSet::new(), Vec::new());
        next(&entries[from].value, places, &mut left);
        while let Some(i) = left.pop() {
            if i == from {
                return true;
            }
            if seen.insert(i) {
                next(&entries[i].value, places, &mut left);
            }
        }
        false
    };
    (0..entries.len())
        .find(|i| !is_only_a_reference(&entries[*i].value, places) && comes_back(*i))
        .map(|i| &entries[i])
}
