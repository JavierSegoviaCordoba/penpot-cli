// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Two saves of the same file at the same time. The file of the server is not ours alone then, and cannot be compared whole with what was worked out: what is
//! looked at is whether it has all that our write changed, also what is of no layer, as the tokens, the colours and the pages.

use std::sync::Arc;

use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::value::{Map, NIL, Value};

use crate::delta::{BY_ID, Delta, PageDelta, Pair, changed, conflict_names};
use crate::expected::Odd;
use crate::same::{EXACT, as_saved};
use crate::state::{Page, State};

const ORDERED: &str = "ordered-map";

/// The items of `of` that `others` does not have.
fn without(of: &[Value], others: &[Value]) -> Vec<Value> {
    of.iter().filter(|item| !others.contains(item)).cloned().collect()
}

fn with(of: &[Value], others: &[Value]) -> Vec<Value> {
    of.iter().filter(|item| others.contains(item)).cloned().collect()
}

/// What came is there, and what went is not.
fn is_set_in(a: &[Value], b: &[Value], c: &[Value]) -> bool {
    without(b, a).iter().all(|came| c.contains(came)) && without(a, b).iter().all(|went| !c.contains(went))
}

/// The same of a list, and its order when we changed it.
fn is_list_in(a: &[Value], b: &[Value], c: &[Value]) -> bool {
    is_set_in(a, b, c) && (with(a, b) == with(b, a) || with(c, b) == with(b, c))
}

/// All of a kind, or not there.
fn all<'a, T>(values: [&'a Value; 3], of: impl Fn(&'a Value) -> Option<T>, nothing: impl Fn() -> T) -> Option<[T; 3]> {
    let [a, b, c] = values.map(|value| if value.is_nil() { Some(nothing()) } else { of(value) });
    Some([a?, b?, c?])
}

fn set(value: &Value) -> Option<&[Value]> {
    if let Value::Set(items) = value { Some(items) } else { None }
}

/// What is inside of something of Penpot with this tag.
fn tagged<'a>(value: &'a Value, tag: &str) -> Option<&'a Value> {
    match value {
        Value::Tagged(tagged) if *tagged.0 == *tag => Some(&tagged.1),
        _ => None,
    }
}

/// The pairs of a map whose order counts.
fn ordered(value: &Value) -> Option<Map> {
    let pairs = tagged(value, ORDERED)?.items()?;
    pairs
        .iter()
        .map(|pair| Some((pair.items()?.first()?.clone(), pair.items()?.get(1)?.clone())))
        .collect()
}

fn keys(map: &Map) -> Vec<Value> {
    map.iter().map(|(key, _)| key.clone()).collect()
}

/// Of a map only the keys that changed count: the rest is of somebody else.
fn is_map_in(a: &Map, b: &Map, c: &Map) -> bool {
    let of = |map: &'_ Map, key: &Value| map.find(key).cloned().unwrap_or_default();
    let all = a.iter().chain(b.iter()).map(|(key, _)| key);
    let mut changed = all.filter(|key| **key != Value::from(kw::MODIFIED_AT) && a.find(key) != b.find(key));
    changed.all(|key| is_in(&of(a, key), &of(b, key), &of(c, key)))
}

/// Whether `c` has what went from `a` to `b`.
fn is_in(a: &Value, b: &Value, c: &Value) -> bool {
    let values = [a, b, c];
    if as_saved(b, c, EXACT) {
        return true;
    }
    if let Some([a, b, c]) = all(values, set, || &[]) {
        return is_set_in(a, b, c);
    }
    if let Some([a, b, c]) = all(values, |value| value.as_map().cloned(), Map::default) {
        return is_map_in(&a, &b, &c);
    }
    if let Some([a, b, c]) = all(values, ordered, Map::default) {
        return is_list_in(&keys(&a), &keys(&b), &keys(&c)) && is_map_in(&a, &b, &c);
    }
    let tag = values.iter().find_map(|value| {
        if let Value::Tagged(tagged) = value {
            Some(tagged.0.to_string())
        } else {
            None
        }
    });
    tag.filter(|tag| tag != ORDERED)
        .and_then(|tag| all(values, |value| tagged(value, &tag), || &NIL))
        .is_some_and(|[a, b, c]| is_in(a, b, c))
}

fn name(value: &Value) -> String {
    value.get(kw::NAME).as_text().unwrap_or_default().to_owned()
}

fn odd(id: Option<Uuid>, name: String, what: &str) -> Odd {
    let what = what.to_owned();
    Odd { id, page: None, name, what }
}

fn of_file(what: &str) -> Odd {
    odd(None, "file".into(), what)
}

fn of_layer(id: Uuid, pair: &Pair, there: &Value) -> Option<Odd> {
    if pair.after.is_nil() {
        return (!there.is_nil()).then(|| odd(Some(id), name(there), "extra"));
    }
    if there.is_nil() {
        return Some(odd(Some(id), name(&pair.after), "missing"));
    }
    let list = |value: &Value| value.items().unwrap_or_default().to_vec();
    let has = |key| {
        let [a, b, c] = [&pair.before, &pair.after, there].map(|layer| layer.get(key));
        if key == kw::SHAPES {
            is_list_in(&list(&a), &list(&b), &list(&c))
        } else {
            key == kw::POSITION_DATA || is_in(&a, &b, &c)
        }
    };
    let lost: Vec<_> = changed(&pair.before, &pair.after).into_iter().filter(|key| !has(*key)).collect();
    (!lost.is_empty()).then(|| odd(Some(id), name(&pair.after), &conflict_names(&lost)))
}

fn layer(page: &Page, id: Uuid) -> Value {
    page.layers.get(id).map_or(Value::Nil, |layer| Value::Shape(layer.clone()))
}

fn of_page(delta: &PageDelta, there: Option<&Page>) -> Vec<Odd> {
    let layer = |id| there.map_or(Value::Nil, |page| layer(page, id));
    let mut odds: Vec<_> = delta.layers.iter().filter_map(|(id, pair)| of_layer(*id, pair, &layer(*id))).collect();
    if let Some(own) = &delta.own {
        let own_there = there.map_or(Value::Nil, |page| Value::Map(Arc::new(page.own.clone())));
        if !is_in(&own.before, &own.after, &own_there) {
            odds.push(odd(Some(delta.id), delta.name.as_text().unwrap_or_default().into(), "page"));
        }
    }
    odds
}

fn of_new_page(id: Uuid, page: &Value, there: Option<&Page>) -> Vec<Odd> {
    let Some(there) = there else {
        return vec![odd(Some(id), name(page), "page")];
    };
    let Ok(page) = Page::read(id, page) else {
        return vec![odd(Some(id), name(page), "page")];
    };
    let ids = page.layers.ids();
    ids.filter_map(|id| of_layer(id, &Pair::new(Value::Nil, layer(&page, id)), &layer(there, id)))
        .collect()
}

/// What the file `there` does not have of what a write changed. Empty when all of it is there.
pub fn missing(delta: &Delta, there: &State) -> Vec<Odd> {
    let mut odds = Vec::new();
    for page in &delta.pages {
        odds.extend(of_page(page, there.page(page.id)));
    }
    for (id, page) in &delta.new {
        odds.extend(of_new_page(*id, page, there.page(*id)));
    }
    let gone = delta.gone.iter().filter(|(id, _)| there.page(*id).is_some());
    odds.extend(gone.map(|(id, page)| odd(Some(*id), name(page), "page")));
    if let Some(order) = &delta.order {
        let [a, b, c] = [&order.before, &order.after, there.data(kw::PAGES)].map(|pages| pages.items().unwrap_or_default());
        if !is_list_in(a, b, c) {
            odds.push(of_file("order of pages"));
        }
    }
    for (key, pairs) in BY_ID.into_iter().zip(&delta.by_id) {
        let lost = pairs.iter().filter(|(id, pair)| !is_in(&pair.before, &pair.after, there.entry(key, *id)));
        odds.extend(lost.map(|(id, pair)| {
            let known = if pair.after.is_nil() { &pair.before } else { &pair.after };
            odd(Some(*id), name(known), key.name())
        }));
    }
    let lost = delta
        .whole
        .iter()
        .filter(|(key, pair)| !is_in(&pair.before, &pair.after, there.data(*key)));
    odds.extend(lost.map(|(key, _)| of_file(key.name())));
    odds
}
