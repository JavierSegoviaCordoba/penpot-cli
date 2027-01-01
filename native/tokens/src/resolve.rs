// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `resolve-tokens` of frontend/src/app/main/data/style_dictionary.cljs (Penpot 2.20.0): the value of every token of the sets that are on.

use std::collections::{HashMap, HashSet};

use penpot_sync_engine::cljs::Keyword;
use penpot_sync_engine::refused::Refused;
use penpot_sync_engine::value::Value;

use crate::dictionary::{self, Entry};
use crate::js::Js;
use crate::parse::{self, Error, Parsed};
use crate::unknown::Unknown;

type Result<T, E = Refused> = std::result::Result<T, E>;

/// A token of the sets that are on.
pub struct Token {
    pub name: String,
    pub kind: Keyword,
    pub value: Value,
}

#[derive(Clone, Debug)]
pub enum Outcome {
    Value(Parsed),
    Errors(Vec<Error>),
    /// It is not worked out here as Penpot does, and why.
    Refused(String),
}

pub type Values = HashMap<String, Outcome>;

/// `clj->js`
fn to_js(value: &Value) -> Result<Js> {
    Ok(match value {
        Value::Nil => Js::Null,
        Value::Bool(b) => Js::Bool(*b),
        Value::Number(n) => Js::Number(*n),
        Value::Text(text) => Js::from(&***text),
        Value::Keyword(name) => Js::from(name.name().rsplit('/').next().unwrap_or_default()),
        Value::Vector(items) | Value::List(items) => Js::List(items.iter().map(to_js).collect::<Result<_>>()?),
        Value::Map(map) => {
            let entry = |(key, value): &(Value, Value)| match to_js(key)? {
                Js::Text(key) => Ok((key, to_js(value)?)),
                _ => Err(Refused::new("a value has a key that is not a text")),
            };
            Js::Object(map.iter().map(entry).collect::<Result<_>>()?)
        }
        _ => return Err(Refused::new("a value is of a kind that tokens do not have")),
    })
}

/// A name whose parts would be taken by the libraries as something of theirs.
fn check_name(name: &str) -> Result<()> {
    let odd = |part: &str| part.is_empty() || part == "value" || part.starts_with('$') || part == "__proto__";
    if name.split('.').any(odd) {
        Err(Refused::new(format!(
            "the token \"{name}\" has a part in its name that changes how all of them are read"
        )))
    } else {
        Ok(())
    }
}

/// The longer of two names where one is the beginning of the other is lost: `a` and `a.b`.
fn hidden(name: &str, names: &HashSet<&str>) -> bool {
    name.match_indices('.').any(|(at, _)| names.contains(&name[..at]))
}

fn outcome(entry: &Entry) -> Result<Outcome, Unknown> {
    if let Some(reason) = &entry.refused {
        return Ok(Outcome::Refused(reason.clone()));
    }
    Ok(match parse::parse(&entry.kind, &entry.value) {
        Err(Unknown::Token(reason)) => Outcome::Refused(reason),
        Err(Unknown::All(reason)) => return Err(Unknown::All(format!("the token \"{}\" {reason}", entry.name))),
        Ok(parsed) if parsed.errors.is_empty() => Outcome::Value(parsed),
        Ok(parsed) => Outcome::Errors(parsed.errors),
    })
}

/// `tokens` have each name once.
pub fn resolve(tokens: &[Token]) -> Result<Values> {
    let failed = |(Unknown::Token(why) | Unknown::All(why))| Refused::new(format!("{why}, and Penpot fails with it"));
    let mut values = Values::new();
    let (valid, empty): (Vec<_>, Vec<_>) = tokens.iter().partition(|token| !token.value.is_nil());
    valid.iter().try_for_each(|token| check_name(&token.name))?;
    let names: HashSet<&str> = valid.iter().map(|token| token.name.as_str()).collect();
    let mut entries = Vec::new();
    for token in valid {
        if hidden(&token.name, &names) {
            values.insert(token.name.clone(), Outcome::Errors(vec!["error.token/name-collision"]));
        } else {
            let value = to_js(&token.value).map_err(|why| Refused::new(format!("the token \"{}\": {why}", token.name)))?;
            entries.push(Entry::new(token.name.clone(), token.kind.name().into(), value));
        }
    }
    dictionary::resolve(&mut entries).map_err(failed)?;
    for entry in &entries {
        values.insert(entry.name.clone(), outcome(entry).map_err(failed)?);
    }
    values.extend(
        empty
            .iter()
            .map(|token| (token.name.clone(), Outcome::Errors(vec!["error.token/empty-input"]))),
    );
    Ok(values)
}
