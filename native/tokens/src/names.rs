// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Names of tokens with a part that means something for the libraries of Penpot. Style Dictionary is given an object with the parts of the names as its
//! keys, and takes some of them as its own: tokens are lost, which Penpot then says that collide with others.

use std::collections::{HashMap, HashSet};

use penpot_sync_engine::cljs::hash;
use penpot_sync_engine::refused::{Refused, Result};

use crate::order::SMALL;

/// The keys that every object has. What is below one never arrives.
const OF_EVERY_OBJECT: [&str; 11] = [
    "constructor",
    "__defineGetter__",
    "__defineSetter__",
    "hasOwnProperty",
    "__lookupGetter__",
    "__lookupSetter__",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toString",
    "valueOf",
    "toLocaleString",
];
/// With one of them anywhere, every token is read in the format of the W3C, and then none has a value.
const OF_W3C: [&str; 2] = ["$value", "$type"];
/// The keys of a token that change it when another token is below.
const OF_A_TOKEN: [&str; 4] = ["value", "type", "name", "original"];

/// What becomes of the names.
#[derive(Debug, Default, PartialEq)]
pub struct Names<'a> {
    /// The ones that have a value or errors of their own.
    pub whole: HashSet<&'a str>,
    /// The groups that are taken as a token, because something in them is called `value`. What refers to one gets an object.
    pub groups: HashSet<&'a str>,
}

/// The longer of two names where one is the beginning of the other is lost: `a` and `a.b`.
fn hidden_by<'a>(name: &'a str, names: &HashMap<&str, usize>) -> Option<&'a str> {
    let (at, _) = name.match_indices('.').find(|(at, _)| names.contains_key(&name[..*at]))?;
    Some(&name[at + 1..])
}

/// The group that a part called `value` turns into a token. The first part of all is only a name.
fn group(name: &str) -> Option<&str> {
    name.match_indices('.')
        .find(|(at, _)| name[at + 1..].split('.').next() == Some("value"))
        .map(|(at, _)| &name[..at])
}

/// What arrives of a name: nothing below a key of every object does, and what is above does.
fn arrives(name: &str) -> &str {
    let lost = std::iter::once(0).chain(name.match_indices('.').map(|(at, _)| at + 1)).find(|at| {
        let part = name[*at..].split('.').next();
        part.is_some_and(|part| OF_EVERY_OBJECT.contains(&part))
    });
    lost.map_or(name, |at| name[..at].trim_end_matches('.'))
}

fn is_below(name: &str, group: &str) -> bool {
    name.strip_prefix(group).is_some_and(|rest| rest.starts_with('.'))
}

fn check(name: &str) -> Result<()> {
    if name.starts_with('$') || name.split('.').any(str::is_empty) {
        return Err(Refused::new(format!("\"{name}\" is not a name that Penpot lets a token have")));
    }
    if name.split('.').any(|part| part == "__proto__") {
        return Err(Refused::new(format!("the token \"{name}\" changes how all of them are read")));
    }
    Ok(())
}

/// The place of each name when Penpot makes its tree with them.
fn places<'a>(names: &[&'a str]) -> HashMap<&'a str, usize> {
    let mut names = names.to_vec();
    if names.len() > SMALL {
        names.sort_by_key(|name| hash::walk_order(hash::string(name)));
    }
    names.into_iter().enumerate().map(|(place, name)| (name, place)).collect()
}

/// A token that is put below another one is another key of it, and with some names it changes it. The one that comes before is only replaced by the other.
fn check_hidden(name: &str, below: &str, places: &HashMap<&str, usize>) -> Result<()> {
    let above = &name[..name.len() - below.len() - 1];
    if places.get(name) < places.get(above) {
        return Ok(());
    }
    let first = below.split('.').next().unwrap_or_default();
    if OF_A_TOKEN.contains(&first) || below.split('.').any(|part| OF_W3C.contains(&part)) {
        return Err(Refused::new(format!("the token \"{name}\" is below another one and changes it")));
    }
    Ok(())
}

/// The names of all the tokens that have a value, in their order.
pub fn read<'a>(names: &[&'a str]) -> Result<Names<'a>> {
    let places = places(names);
    let mut read = Names::default();
    let mut keys = Vec::new();
    for name in names {
        check(name)?;
        if let Some(below) = hidden_by(name, &places) {
            check_hidden(name, below, &places)?;
            continue;
        }
        keys.push(arrives(name));
        if arrives(name) == *name {
            read.whole.insert(name);
        }
    }
    if keys.iter().flat_map(|name| name.split('.')).any(|part| OF_W3C.contains(&part)) {
        return Ok(Names::default());
    }
    let is_first = |part| keys.iter().any(|name| name.split('.').next() == Some(part));
    if is_first("value") && is_first("type") {
        return Err(Refused::new(
            "there are tokens that begin with `value` and with `type`, and they change how all of them are read",
        ));
    }
    // the last part of a name that does not arrive whole has nothing in it, and it is there
    read.groups = keys.iter().filter_map(|name| group(name)).collect();
    let groups = &read.groups;
    read.whole.retain(|name| !groups.iter().any(|group| is_below(name, group)));
    Ok(read)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn whole(names: &[&'static str]) -> Vec<&'static str> {
        let mut whole: Vec<_> = read(names).unwrap().whole.into_iter().collect();
        whole.sort_unstable();
        whole
    }

    #[test]
    fn names_that_are_lost() {
        assert_eq!(whole(&["a", "a.b", "c.d"]), ["a", "c.d"]);
        assert_eq!(whole(&["a.type", "a"]), ["a"]);
        assert_eq!(whole(&["a.toString", "a.b"]), ["a.b"]);
        assert_eq!(whole(&["a.value", "a.b", "value.c", "ab"]), ["ab", "value.c"]);
        assert!(whole(&["a.$value.b", "c"]).is_empty());
        assert_eq!(whole(&["a.value.toString", "a.b", "c"]), ["c"]);
        assert_eq!(whole(&["a.toString.$value", "c"]), ["c"]);
    }

    #[test]
    fn names_that_are_refused() {
        for names in [
            ["a", "a.type"],
            ["a..b", "c"],
            ["$a", "c"],
            ["a", "a.b.$type"],
            ["value", "type.a"],
            ["a.__proto__", "b"],
        ] {
            assert!(read(&names).is_err(), "{names:?}");
        }
    }
}
