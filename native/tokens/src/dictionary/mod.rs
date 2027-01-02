// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Style Dictionary 5.8.0 (Apache 2.0), as Penpot sets it up (`setup-style-dictionary` and `default-config` of app.main.data.style-dictionary):
//! each value is transformed once it has no references, and a reference is taken once its token is transformed.

mod circles;
mod dimension;
mod math;
mod references;
mod transforms;

use std::collections::{HashMap, HashSet};

use crate::js::Js;
use crate::unknown::Unknown;

pub struct Entry {
    pub name: String,
    pub kind: String,
    pub value: Js,
    /// If the value had references before anything was done.
    referred: bool,
    /// Why the value is not known here. What refers to it is not known either.
    pub refused: Option<String>,
}

impl Entry {
    pub fn new(name: String, kind: String, value: Js) -> Self {
        let referred = references::any(&value);
        Self {
            name,
            kind,
            value,
            referred,
            refused: None,
        }
    }

    /// A group that is taken as a token. Its value is an object with what is in it.
    pub fn of_a_group(name: String) -> Self {
        let refused = Some(format!("the group \"{name}\" has something called `value`, and it is taken as a token"));
        Self {
            refused,
            ..Self::new(name, String::new(), Js::Null)
        }
    }
}

/// The entries by their name between braces, as they are referred to.
type Places = HashMap<String, usize>;

fn transform_ready(entries: &mut [Entry], done: &mut [bool], deferred: &mut HashSet<String>) {
    for (entry, done) in entries.iter_mut().zip(done) {
        if *done {
            continue;
        }
        let key = format!("{{{}}}", entry.name);
        if entry.refused.is_none() && references::any(&entry.value) {
            deferred.insert(key);
            continue;
        }
        if entry.refused.is_none()
            && let Err(reason) = transforms::transform(entry)
        {
            entry.refused = Some(reason.0);
        }
        deferred.remove(&key);
        *done = true;
    }
}

fn resolve_all(entries: &mut [Entry], places: &Places, ignored: &HashSet<String>) -> Result<(), Unknown> {
    let mut circular = HashSet::new();
    for i in 0..entries.len() {
        if entries[i].refused.is_some() || !references::any(&entries[i].value) {
            continue;
        }
        let mut value = entries[i].value.clone();
        let mut search = references::Search {
            entries,
            places,
            ignored,
            circular: &mut circular,
        };
        match search.resolve_inside(&mut value, &entries[i].name) {
            Ok(()) => entries[i].value = value,
            Err(Unknown::Token(reason)) => entries[i].refused = Some(reason),
            Err(all) => return Err(all),
        }
    }
    Ok(())
}

/// Every value with its references and its maths done. What cannot be found stays as it was written.
pub fn resolve(entries: &mut [Entry]) -> Result<(), Unknown> {
    let places: Places = entries.iter().enumerate().map(|(i, entry)| (format!("{{{}}}", entry.name), i)).collect();
    if let Some(entry) = circles::endless(entries, &places) {
        return Err(Unknown::All(format!("the token \"{}\" refers to itself", entry.name)));
    }
    let (mut done, mut deferred, mut before) = (vec![false; entries.len()], HashSet::new(), 0);
    loop {
        transform_ready(entries, &mut done, &mut deferred);
        resolve_all(entries, &places, &deferred)?;
        if deferred.is_empty() {
            return Ok(());
        }
        if deferred.len() == before {
            return resolve_all(entries, &places, &HashSet::new());
        }
        before = deferred.len();
    }
}
