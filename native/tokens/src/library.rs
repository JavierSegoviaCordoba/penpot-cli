// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The tokens that are on in a file: `lookup-tokens-lib` and `lookup-tokens-status` of frontend/src/app/main/data/helpers.cljs, and
//! `get-tokens-in-active-sets` of common/src/app/common/files/tokens.cljc (Penpot 2.20.0). Themes are not read: Penpot keeps written the
//! sets that they turn on.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::model::Files;
use penpot_sync_engine::refused::{Refused, Result};
use penpot_sync_engine::value::Value;

use crate::resolve::Token;

fn inside(value: &Value, tag: &str) -> Result<Value> {
    match value {
        Value::Tagged(tagged) if &*tagged.0 == tag => Ok(tagged.1.clone()),
        _ => Err(Refused::new(format!("where there should be a {tag} there is something else"))),
    }
}

/// The values of an ordered map, each one with its name.
fn entries(value: &Value) -> Result<Vec<(String, Value)>> {
    let inside = inside(value, "ordered-map")?;
    let pair = |entry: &Value| match entry.items() {
        Some([Value::Text(name), value]) => Ok((name.to_string(), value.clone())),
        _ => Err(Refused::new("the tokens have an entry that is not a name and a value")),
    };
    inside.items().unwrap_or_default().iter().map(pair).collect()
}

/// `get-sets`: each set, the ones inside of a group where the group is.
fn sets(tree: &Value, found: &mut Vec<Value>) -> Result<()> {
    for (_, node) in entries(tree)? {
        match &node {
            Value::Tagged(tagged) if &*tagged.0 == "ordered-map" => sets(&node, found)?,
            _ => found.push(inside(&node, "penpot/token-set")?),
        }
    }
    Ok(())
}

fn token(name: String, value: &Value) -> Result<Token> {
    let value = inside(value, "penpot/token")?;
    let kind = value.get(kw::TYPE).as_keyword();
    Ok(Token {
        kind: kind.ok_or_else(|| Refused::new(format!("the token \"{name}\" has no type")))?,
        value: value.get(Keyword::new("value")),
        name,
    })
}

/// `None` when the file has no tokens to follow, and Penpot does nothing.
pub fn active_tokens(files: &Files, file: Uuid) -> Result<Option<Vec<Token>>> {
    let file = files
        .get(&file)
        .ok_or_else(|| Refused::new("the file that takes the tokens was not given"))?;
    let source = file.data(Keyword::new("tokens-source")).as_uuid().unwrap_or(file.id);
    let library = files
        .get(&source)
        .map(|source| source.data(Keyword::new("tokens-lib")))
        .unwrap_or_default();
    let status = file.data(Keyword::new("tokens-status"));
    if library.is_nil() || status.is_nil() {
        return Ok(None);
    }
    let on = inside(&status, "penpot/tokens-status")?.get(Keyword::new("active-set-ids"));
    let on: HashSet<Uuid> = on.items().unwrap_or_default().iter().filter_map(Value::as_uuid).collect();
    let mut all = Vec::new();
    sets(&inside(&library, "penpot/tokens-lib")?.get(Keyword::new("sets")), &mut all)?;
    let (mut tokens, mut places): (Vec<Token>, HashMap<String, usize>) = Default::default();
    for set in all.iter().filter(|set| set.get(kw::ID).as_uuid().is_some_and(|id| on.contains(&id))) {
        for (name, value) in entries(&set.get(Keyword::new("tokens")))? {
            let token = token(name, &value)?;
            // A later set changes the value and leaves the place.
            match places.get(&token.name) {
                Some(at) => tokens[*at] = token,
                None => {
                    places.insert(token.name.clone(), tokens.len());
                    tokens.push(token);
                }
            }
        }
    }
    Ok(Some(tokens))
}

/// The change `:set-token` of a library, when it only gives a token another value.
pub fn set_token(library: &mut Value, change: &Value) -> Result<()> {
    let get = |name: &str| change.get(Keyword::new(name));
    let (set, token, attributes) = (get("set-id"), get("token-id"), get("attrs"));
    if attributes.is_nil() {
        return Err(Refused::new("a token is deleted, and that is not done yet"));
    }
    match replace(library, &set, &token, &attributes)? {
        true => Ok(()),
        false => Err(Refused::new("a token that is not in the library changes")),
    }
}

/// Goes down to the token through the maps. Says whether it was there.
fn replace(value: &mut Value, set: &Value, token: &Value, attributes: &Value) -> Result<bool> {
    match value {
        Value::Tagged(tagged) if &*tagged.0 == "penpot/token-set" && tagged.1.get(kw::ID) != *set => Ok(false),
        Value::Tagged(tagged) if &*tagged.0 == "penpot/token" => {
            if tagged.1.get(kw::ID) != *token {
                return Ok(false);
            }
            if tagged.1.get(kw::NAME) != attributes.get(kw::NAME) {
                return Err(Refused::new("a token changes its name, and that is not done yet"));
            }
            let (tag, inside) = tagged.as_ref().clone();
            let mut map = inside.as_map().cloned().unwrap_or_default();
            if let Some(attributes) = attributes.as_map() {
                attributes.iter().for_each(|(key, value)| map.insert(key.clone(), value.clone()));
            }
            *value = Value::Tagged(Arc::new((tag, Value::Map(Arc::new(map)))));
            Ok(true)
        }
        Value::Tagged(tagged) => replace(&mut Arc::make_mut(tagged).1, set, token, attributes),
        Value::Vector(items) => {
            let at = items.iter().position(|item| has(item, set, token));
            at.map_or(Ok(false), |at| replace(&mut Arc::make_mut(items)[at], set, token, attributes))
        }
        Value::Map(map) => {
            let Some((key, mut inside)) = map.iter().find(|(_, inside)| has(inside, set, token)).cloned() else {
                return Ok(false);
            };
            let found = replace(&mut inside, set, token, attributes)?;
            Arc::make_mut(map).insert(key, inside);
            Ok(found)
        }
        _ => Ok(false),
    }
}

fn has(value: &Value, set: &Value, token: &Value) -> bool {
    match value {
        Value::Tagged(tagged) if &*tagged.0 == "penpot/token" => tagged.1.get(kw::ID) == *token,
        Value::Tagged(tagged) if &*tagged.0 == "penpot/token-set" && tagged.1.get(kw::ID) != *set => false,
        Value::Tagged(tagged) => has(&tagged.1, set, token),
        Value::Vector(items) => items.iter().any(|item| has(item, set, token)),
        Value::Map(map) => map.iter().any(|(_, inside)| has(inside, set, token)),
        _ => false,
    }
}
