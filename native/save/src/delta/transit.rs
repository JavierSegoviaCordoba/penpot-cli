// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A delta as `history/<id>.<n>.delta` has it, that `penpot-cli` reads and writes too.

use std::sync::Arc;

use anyhow::{Context, Result};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::value::{Map, Value};

use super::{BY_ID, Delta, PageDelta, Pair, WHOLE};

fn key(name: &str) -> Keyword {
    Keyword::new(name)
}

fn pair_value(pair: &Pair) -> Value {
    Value::vector(vec![pair.before.clone(), pair.after.clone()])
}

fn pair(value: &Value) -> Result<Pair> {
    match value.items() {
        Some([before, after]) => Ok(Pair::new(before.clone(), after.clone())),
        _ => anyhow::bail!("a change of the history does not say a before and an after"),
    }
}

fn by_id(entries: impl IntoIterator<Item = (Uuid, Value)>) -> Value {
    Value::Map(Arc::new(entries.into_iter().map(|(id, value)| (id.into(), value)).collect()))
}

fn pairs_value(pairs: &[(Uuid, Pair)]) -> Value {
    by_id(pairs.iter().map(|(id, pair)| (*id, pair_value(pair))))
}

fn entries<T>(value: &Value, read: impl Fn(&Value) -> Result<T>) -> Result<Vec<(Uuid, T)>> {
    let entries = value.as_map().map_or(&[][..], |map| map.iter().as_slice());
    let one = |(id, value): &(Value, Value)| Ok((id.as_uuid().context("the history has something without its id")?, read(value)?));
    entries.iter().map(one).collect()
}

/// What is there, or nothing when it is a nil.
fn optional(value: &Value) -> Result<Option<Pair>> {
    if value.is_nil() { Ok(None) } else { pair(value).map(Some) }
}

impl Delta {
    pub fn to_value(&self) -> Value {
        let mut all = Map::default();
        let mut put = |key: Keyword, is_there: bool, value: &dyn Fn() -> Value| {
            if is_there {
                all.set(key, value());
            }
        };
        put(kw::PAGES, !self.pages.is_empty(), &|| {
            by_id(self.pages.iter().map(|page| (page.id, page.to_value())))
        });
        put(key("new"), !self.new.is_empty(), &|| by_id(self.new.iter().cloned()));
        put(key("gone"), !self.gone.is_empty(), &|| by_id(self.gone.iter().cloned()));
        for (key, pairs) in BY_ID.into_iter().zip(&self.by_id) {
            put(key, !pairs.is_empty(), &|| pairs_value(pairs));
        }
        for (key, pair) in self.order.iter().map(|order| (key("order"), order)) {
            put(key, true, &|| pair_value(pair));
        }
        for (key, pair) in &self.whole {
            put(*key, true, &|| pair_value(pair));
        }
        Value::Map(Arc::new(all))
    }

    pub fn from_value(value: &Value) -> Result<Self> {
        let page = |id, page: &Value| {
            Ok(PageDelta {
                id,
                name: page.get(kw::NAME),
                layers: entries(&page.get(kw::OBJECTS), pair)?,
                own: optional(&page.get(kw::PAGE))?,
            })
        };
        let pages = entries(&value.get(kw::PAGES), |page| Ok(page.clone()))?;
        let whole = |key| Ok(optional(&value.get(key))?.map(|pair| (key, pair)));
        let [components, colors, typographies] = BY_ID.map(|key| entries(&value.get(key), pair));
        Ok(Self {
            pages: pages.iter().map(|(id, value)| page(*id, value)).collect::<Result<_>>()?,
            new: entries(&value.get(key("new")), |page| Ok(page.clone()))?,
            gone: entries(&value.get(key("gone")), |page| Ok(page.clone()))?,
            order: optional(&value.get(key("order")))?,
            by_id: [components?, colors?, typographies?],
            whole: WHOLE
                .map(key)
                .into_iter()
                .map(whole)
                .collect::<Result<Vec<Option<_>>>>()?
                .into_iter()
                .flatten()
                .collect(),
        })
    }
}

impl PageDelta {
    fn to_value(&self) -> Value {
        let mut page = Map::default();
        page.set(kw::NAME, self.name.clone());
        if !self.layers.is_empty() {
            page.set(kw::OBJECTS, pairs_value(&self.layers));
        }
        if let Some(own) = &self.own {
            page.set(kw::PAGE, pair_value(own));
        }
        Value::Map(Arc::new(page))
    }
}
