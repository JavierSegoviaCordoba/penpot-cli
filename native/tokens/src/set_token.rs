// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The change `:set-token` in the tokens of a library: `process-change` of common/src/app/common/files/changes.cljc 1084, with `add-token`, `update-token` and
//! `delete-token` of common/src/app/common/types/tokens_lib.cljc (Penpot 2.20.0). The times of the changes are not written.

use std::sync::Arc;

use penpot_sync_engine::cljs::{Keyword, kw};
use penpot_sync_engine::refused::{Refused, Result};
use penpot_sync_engine::value::{Map, Value};

/// The tokens of a set, in their order, each one with its name.
type Entries = Vec<(Value, Value)>;

/// Gives a token another value or another name, adds it or takes it away. A set that is not there changes nothing, as in Penpot.
pub fn set_token(library: &mut Value, change: &Value) -> Result<()> {
    let get = |name: &str| change.get(Keyword::new(name));
    let (set, token, attributes) = (get("set-id"), get("token-id"), get("attrs"));
    in_set(library, &set, &|found| {
        let tokens = Keyword::new("tokens");
        let mut entries = read(found.get(tokens))?;
        edit(&mut entries, &token, &attributes)?;
        let pairs = entries.into_iter().map(|(name, token)| Value::vector(vec![name, token])).collect();
        found.set(tokens, Value::Tagged(Arc::new(("ordered-map".into(), Value::vector(pairs)))));
        Ok(())
    })
}

/// Goes down to the set through the groups.
fn in_set(value: &mut Value, set: &Value, edit: &impl Fn(&mut Map) -> Result<()>) -> Result<()> {
    if !has(value, set) {
        return Ok(());
    }
    match value {
        Value::Tagged(tagged) if &*tagged.0 == "penpot/token-set" => match &mut Arc::make_mut(tagged).1 {
            Value::Map(map) => edit(Arc::make_mut(map)),
            _ => Err(Refused::new("a set of tokens is not a map")),
        },
        Value::Tagged(tagged) => in_set(&mut Arc::make_mut(tagged).1, set, edit),
        Value::Vector(items) => Arc::make_mut(items).iter_mut().try_for_each(|item| in_set(item, set, edit)),
        Value::Map(map) => {
            let sets = Keyword::new("sets");
            let mut inside = map.get(sets).clone();
            in_set(&mut inside, set, edit)?;
            Arc::make_mut(map).set(sets, inside);
            Ok(())
        }
        _ => Ok(()),
    }
}

fn has(value: &Value, set: &Value) -> bool {
    match value {
        Value::Tagged(tagged) if &*tagged.0 == "penpot/token-set" => tagged.1.get(kw::ID) == *set,
        Value::Tagged(tagged) => has(&tagged.1, set),
        Value::Vector(items) => items.iter().any(|item| has(item, set)),
        Value::Map(map) => has(map.get(Keyword::new("sets")), set),
        _ => false,
    }
}

fn read(tokens: &Value) -> Result<Entries> {
    let wrong = || Refused::new("the tokens of a set are not an ordered map");
    let Value::Tagged(tagged) = tokens else { return Err(wrong()) };
    let pair = |entry: &Value| match entry.items() {
        Some([name, token]) => Ok((name.clone(), token.clone())),
        _ => Err(wrong()),
    };
    tagged.1.items().unwrap_or_default().iter().map(pair).collect()
}

/// `assoc` of an ordered map: a name that is there keeps its place.
fn assoc(entries: &mut Entries, name: Value, token: Value) {
    match entries.iter_mut().find(|(known, _)| *known == name) {
        Some((_, known)) => *known = token,
        None => entries.push((name, token)),
    }
}

fn inside(token: &Value) -> Map {
    match token {
        Value::Tagged(tagged) => tagged.1.as_map().cloned().unwrap_or_default(),
        _ => Map::default(),
    }
}

fn edit(entries: &mut Entries, id: &Value, attributes: &Value) -> Result<()> {
    let found = entries.iter().find(|(_, token)| inside(token).get(kw::ID) == id);
    let old = found.map(|(_, token)| inside(token));
    let Some(attributes) = attributes.as_map() else {
        let name = old.map(|old| old.get(kw::NAME).clone()).unwrap_or_default();
        entries.retain(|(known, _)| *known != name);
        return Ok(());
    };
    let mut token = old.clone().unwrap_or_default();
    for (key, value) in attributes.iter() {
        token.insert(key.clone(), value.clone());
    }
    let description = Keyword::new("description");
    if token.get(description).is_nil() {
        token.set(description, "");
    }
    if token.get(kw::ID).is_nil() {
        return Err(Refused::new("a new token has no id"));
    }
    let name = token.get(kw::NAME).clone();
    let token = Value::Tagged(Arc::new(("penpot/token".into(), Value::Map(Arc::new(token)))));
    let Some(old) = old.map(|old| old.get(kw::NAME).clone()).filter(|old| *old != name) else {
        assoc(entries, name, token);
        return Ok(());
    };
    // `oassoc-before`: a later token that already has the new name wins, and the one that is renamed is lost.
    let at = entries.iter().position(|(known, _)| *known == old).unwrap_or(entries.len());
    let rest = entries.split_off(at);
    assoc(entries, name, token);
    rest.into_iter().for_each(|(name, token)| assoc(entries, name, token));
    entries.retain(|(known, _)| *known != old);
    Ok(())
}
