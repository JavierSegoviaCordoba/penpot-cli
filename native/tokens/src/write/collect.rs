// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Which value goes to which attributes of which layers: `collect-shapes-update-info` and the functions that it uses. Two layers with the same
//! attributes share the order of the first one, and only the first attribute that is known says what is done: that is why a layer can lose some.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use penpot_sync_engine::cljs::{Keyword, Uuid, hash, kw};
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::refused::{Refused, Result};
use penpot_sync_engine::value::{Map, Value, ordered};

use super::action::Action;
use super::active::Active;
use crate::order::{Attributes, SMALL};

/// The layers that get a value, by the place of the value.
type Places = Vec<(usize, Vec<Uuid>)>;

pub struct Group {
    pub action: Action,
    pub attributes: Attributes,
    pub values: Places,
}

/// In the order of a map whose keys are sets.
fn in_order<T>(items: Vec<(Attributes, T)>) -> Vec<(Attributes, T)> {
    let hashed = items.len() > SMALL;
    ordered(items.into_iter(), hashed, |(attributes, _)| Some(attributes.hash_code())).unwrap_or_default()
}

/// In the order of a map whose keys are values. A nil goes first when it is big.
fn by_value<T>(active: &Active, mut items: Vec<(usize, T)>) -> Vec<(usize, T)> {
    if items.len() <= SMALL {
        return items;
    }
    items.sort_by_key(|(place, _)| (*place != 0, hash::walk_order(active.hash_of(*place))));
    items
}

/// `invert-collect-key-vals`
fn invert(active: &Active, applied: &Map) -> Result<Vec<(Attributes, usize)>> {
    let mut values: Vec<(usize, Attributes)> = Vec::new();
    let entries = applied
        .walk()
        .ok_or_else(|| Refused::new("the tokens of a layer have a key that is not a name"))?;
    for (key, name) in entries {
        let (Some(key), Some(name)) = (key.as_keyword(), name.as_text()) else {
            return Err(Refused::new("the tokens of a layer are not written as names"));
        };
        let Some(place) = active.token(name)? else { continue };
        match values.iter_mut().find(|(known, _)| *known == place) {
            Some((_, attributes)) => attributes.add(key),
            None => {
                let mut attributes = Attributes::default();
                attributes.add(key);
                values.push((place, attributes));
            }
        }
    }
    let values = by_value(active, values);
    Ok(in_order(values.into_iter().map(|(place, attributes)| (attributes, place)).collect()))
}

/// `split-attribute-groups`
fn split(groups: Vec<(Attributes, usize)>) -> Vec<(Attributes, usize)> {
    let sizes = Action::Dimensions.attributes();
    let (gap, padding, margin) = (Action::Gap.attributes(), Action::Padding.attributes(), Action::Margin.attributes());
    let mut done = Vec::new();
    for (attributes, place) in groups {
        let mut add = |some: Attributes| {
            if !some.is_empty() {
                done.push((some, place));
            }
        };
        if attributes.has_any(&sizes) {
            let (sizes, others) = attributes.split(&sizes);
            add(sizes);
            add(others);
        } else if [&gap, &padding, &margin].iter().any(|keys| attributes.has_any(keys)) {
            let (gap, rest) = attributes.split(&gap);
            let (padding, others) = rest.split(&padding);
            add(gap);
            add(others);
            add(padding);
        } else {
            add(attributes);
        }
    }
    in_order(done)
}

fn of_layer(active: &Active, applied: &Map) -> Result<Vec<(Attributes, Vec<Keyword>, usize)>> {
    let groups = split(invert(active, applied)?);
    Ok(groups
        .into_iter()
        .map(|(attributes, place)| (attributes.clone(), attributes.sorted(), place))
        .collect())
}

/// All the layers of a page, as ClojureScript walks them.
pub fn walked(objects: &Objects) -> Vec<Uuid> {
    let mut layers: Vec<Uuid> = objects.ids().collect();
    if objects.is_hashed() {
        layers.sort_by_cached_key(|id| objects.place(*id));
    }
    layers
}

/// `collect-shapes-update-info`
pub fn collect(active: &Active, objects: &Objects, layers: Vec<Uuid>) -> Result<Vec<Group>> {
    // Most layers share their tokens with others of the same style, which are kept once.
    let mut known: HashMap<*const Map, (Arc<Map>, Rc<Vec<_>>)> = HashMap::new();
    let mut places: HashMap<Vec<Keyword>, usize> = HashMap::new();
    let mut found: Vec<(Attributes, Places)> = Vec::new();
    for id in layers {
        let Some(Value::Map(applied)) = objects.get(id).map(|shape| shape.get(kw::APPLIED_TOKENS)) else {
            continue;
        };
        let groups = match known.get(&Arc::as_ptr(&applied)) {
            Some((_, groups)) => groups.clone(),
            None => {
                let groups = Rc::new(of_layer(active, &applied)?);
                known.insert(Arc::as_ptr(&applied), (applied, groups.clone()));
                groups
            }
        };
        for (attributes, key, place) in groups.iter() {
            let at = *places.entry(key.clone()).or_insert_with(|| {
                found.push((attributes.clone(), Vec::new()));
                found.len() - 1
            });
            let values = &mut found[at].1;
            match values.iter_mut().find(|(known, _)| known == place) {
                Some((_, ids)) => ids.push(id),
                None => values.push((*place, vec![id])),
            }
        }
    }
    in_order(found)
        .into_iter()
        .map(|(attributes, values)| group(active, attributes, values))
        .collect()
}

fn group(active: &Active, attributes: Attributes, values: Places) -> Result<Group> {
    let first = attributes
        .walk()
        .into_iter()
        .next()
        .ok_or_else(|| Refused::new("a group of attributes is empty"))?;
    // Penpot takes the first one that it knows, and it knows all but the ones that are refused here.
    let action = Action::of(first)?;
    attributes.walk().into_iter().try_for_each(|attribute| Action::of(attribute).map(drop))?;
    let in_set = |ids: Vec<Uuid>| {
        let hashed = ids.len() > SMALL;
        ordered(ids.into_iter(), hashed, |id| Some(id.hash_code())).unwrap_or_default()
    };
    let values = by_value(active, values).into_iter().map(|(place, ids)| (place, in_set(ids))).collect();
    Ok(Group { action, attributes, values })
}
