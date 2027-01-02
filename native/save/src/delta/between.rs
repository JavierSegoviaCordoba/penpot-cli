// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Compares two states of a file.

use std::sync::Arc;

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::value::{Map, Value};
use rustc_hash::FxHashSet;

use super::{BY_ID, Delta, PAGE_KEPT, PageDelta, Pair, WHOLE};
use crate::same::{FAR, same};
use crate::state::{Page, State};

impl Delta {
    pub fn between(before: &State, after: &State) -> Self {
        let pages = after.pages().iter().filter_map(|page| of_page(before.page(page.id)?, page));
        let only = |these: &State, others: &State| {
            let pages = these.pages().iter().filter(|page| others.page(page.id).is_none());
            pages.map(|page| (page.id, page.to_value())).collect()
        };
        let (old, new) = (before.data(kw::PAGES), after.data(kw::PAGES));
        let whole = WHOLE.map(Keyword::new).into_iter().filter_map(|key| {
            let (old, new) = (before.data(key), after.data(key));
            (!same(old, new, FAR)).then(|| (key, Pair::new(old.clone(), new.clone())))
        });
        Self {
            pages: pages.collect(),
            new: only(after, before),
            gone: only(before, after),
            order: (old != new).then(|| Pair::new(old.clone(), new.clone())),
            by_id: BY_ID.map(|key| entries(before.data(key).as_map(), after.data(key).as_map())),
            whole: whole.collect(),
        }
    }
}

/// What changed in the data of a file and a delta does not say. With any of it a write would lose something in silence.
pub fn not_said(before: &State, after: &State) -> Vec<Keyword> {
    let known = |key: &Keyword| BY_ID.contains(key) || WHOLE.contains(&key.name()) || *key == kw::PAGES;
    let keys = before.data_keys().chain(after.data_keys()).collect::<FxHashSet<_>>();
    let changed = |key: &Keyword| !same(before.data(*key), after.data(*key), FAR);
    let mut odd: Vec<_> = keys.into_iter().filter(|key| !known(key) && changed(key)).collect();
    odd.sort_unstable_by_key(|key| key.name());
    odd
}

fn of_page(before: &Page, after: &Page) -> Option<PageDelta> {
    let layers = layers(&before.layers, &after.layers);
    let (old, new) = (kept(before), kept(after));
    let own = (old != new).then(|| Pair::new(old, new));
    (own.is_some() || !layers.is_empty()).then(|| PageDelta {
        id: after.id,
        name: after.own.get(kw::NAME).clone(),
        layers,
        own,
    })
}

fn kept(page: &Page) -> Value {
    let keys = PAGE_KEPT.map(|name| Value::from(Keyword::new(name)));
    let there = keys.into_iter().filter_map(|key| Some((key.clone(), page.own.find(&key)?.clone())));
    Value::Map(Arc::new(there.collect()))
}

/// The layers that are not the same, also the ones that are only on one side.
pub fn layers(before: &Objects, after: &Objects) -> Vec<(Uuid, Pair)> {
    let value = |layers: &Objects, id| layers.get(id).map_or(Value::Nil, |layer| Value::Shape(layer.clone()));
    let pair = |id| (id, Pair::new(value(before, id), value(after, id)));
    let lost = before.ids().filter(|id| !after.contains(*id)).map(pair);
    let changed = after.ids().filter(|id| match (before.get(*id), after.get(*id)) {
        (Some(old), Some(new)) => !Arc::ptr_eq(old, new) && old != new,
        _ => true,
    });
    changed.map(pair).chain(lost).collect()
}

fn entries(before: Option<&Map>, after: Option<&Map>) -> Vec<(Uuid, Pair)> {
    let of = |map: Option<&Map>, key: &Value| map.map_or(Value::Nil, |map| map.get(key.clone()).clone());
    let keys = |map: Option<&Map>| {
        map.map(|map| map.iter().map(|(key, _)| key.clone()).collect::<Vec<_>>())
            .unwrap_or_default()
    };
    let lost = keys(before).into_iter().filter(|key| after.is_none_or(|after| after.find(key).is_none()));
    let pairs = keys(after).into_iter().chain(lost).filter_map(|key| {
        let pair = Pair::new(of(before, &key), of(after, &key));
        let untouched = match (&pair.before, &pair.after) {
            (Value::Map(old), Value::Map(new)) => Arc::ptr_eq(old, new) || old == new,
            (old, new) => old == new,
        };
        (!untouched).then_some((key.as_uuid()?, pair))
    });
    pairs.collect()
}
