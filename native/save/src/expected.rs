// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What the server must have after a write: a number for each thing of the file, that is a hundredth of the file in memory.

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::value::{NIL, Value};
use rustc_hash::FxHashMap;

use crate::delta::{BY_ID, PAGE_KEPT, WHOLE};
use crate::fingerprint;
use crate::state::{Page, State};

type Numbers = FxHashMap<Uuid, u64>;

/// Something that is not as it was sent.
#[derive(Clone, Debug, PartialEq)]
pub struct Odd {
    pub id: Option<Uuid>,
    pub page: Option<Uuid>,
    pub name: String,
    pub what: String,
}

struct ExpectedPage {
    own: u64,
    layers: Numbers,
}

pub struct Expected {
    pages: FxHashMap<Uuid, ExpectedPage>,
    order: u64,
    by_id: [Numbers; 3],
    whole: [u64; WHOLE.len()],
}

fn numbers_of(layers: &Objects) -> Numbers {
    let of_one = |id| Some((id, fingerprint::of(&Value::Shape(layers.get(id)?.clone()))));
    layers.ids().filter_map(of_one).collect()
}

fn own(page: &Page) -> u64 {
    let kept = PAGE_KEPT.map(|name| page.own.get(Keyword::new(name)).clone());
    fingerprint::of(&Value::vector(kept.to_vec()))
}

fn entries(state: &State, key: Keyword) -> Numbers {
    let entries = state.data(key).as_map().map_or(&[][..], |map| map.iter().as_slice());
    entries
        .iter()
        .filter_map(|(id, entry)| Some((id.as_uuid()?, fingerprint::of(entry))))
        .collect()
}

fn whole(state: &State) -> [u64; WHOLE.len()] {
    WHOLE.map(|name| fingerprint::of(state.data(Keyword::new(name))))
}

fn name(value: &Value) -> String {
    value.get(kw::NAME).as_text().unwrap_or_default().to_owned()
}

impl Odd {
    fn of_file(what: &str) -> Self {
        Self {
            id: None,
            page: None,
            name: "file".into(),
            what: what.into(),
        }
    }

    fn of(id: Uuid, name: String, what: &str) -> Self {
        Self {
            id: Some(id),
            page: None,
            name,
            what: what.into(),
        }
    }
}

/// What of `there` is not as in `expected`: another one, one more or one less.
fn compare<'a>(expected: &Numbers, there: &Numbers, value: impl Fn(Uuid) -> &'a Value, what: &str) -> Vec<Odd> {
    let lost = expected.keys().filter(|id| !there.contains_key(id));
    let lost = lost.map(|id| Odd::of(*id, String::new(), "missing"));
    let other = there.iter().filter(|(id, number)| expected.get(id) != Some(number));
    let other = other.map(|(id, _)| Odd::of(*id, name(value(*id)), if expected.contains_key(id) { what } else { "extra" }));
    lost.chain(other).collect()
}

impl Expected {
    pub fn of(state: &State) -> Self {
        let page = |page: &Page| {
            let layers = numbers_of(&page.layers);
            (page.id, ExpectedPage { own: own(page), layers })
        };
        Self {
            pages: state.pages().iter().map(page).collect(),
            order: fingerprint::of(state.data(kw::PAGES)),
            by_id: BY_ID.map(|key| entries(state, key)),
            whole: whole(state),
        }
    }

    /// What a page that the server has is not as it was sent.
    pub fn odd_in_page(&self, page: Uuid, there: &Objects) -> Vec<Odd> {
        let Some(expected) = self.pages.get(&page) else {
            return vec![Odd::of(page, String::new(), "page")];
        };
        let found = numbers_of(there);
        let mut odd = compare(&expected.layers, &found, |_| &NIL, "changed");
        for odd in &mut odd {
            let layer = odd.id.and_then(|id| there.get(id));
            odd.name = layer
                .and_then(|layer| Some(layer.get(kw::NAME).as_text()?.to_owned()))
                .unwrap_or_default();
            odd.page = Some(page);
        }
        odd
    }

    /// The same of the whole file.
    pub fn odd_in(&self, there: &State) -> Vec<Odd> {
        let mut odd = Vec::new();
        for page in there.pages() {
            odd.extend(self.odd_in_page(page.id, &page.layers));
            if self.pages.get(&page.id).is_some_and(|expected| expected.own != own(page)) {
                let name = page.own.get(kw::NAME).as_text().unwrap_or_default().to_owned();
                odd.push(Odd::of(page.id, name, "page"));
            }
        }
        let lost = self.pages.keys().filter(|id| there.page(**id).is_none());
        odd.extend(lost.map(|id| Odd::of(*id, String::new(), "missing page")));
        if self.order != fingerprint::of(there.data(kw::PAGES)) {
            odd.push(Odd::of_file("order of pages"));
        }
        for (key, expected) in BY_ID.into_iter().zip(&self.by_id) {
            odd.extend(compare(expected, &entries(there, key), |id| there.entry(key, id), key.name()));
        }
        let now = whole(there);
        let others = WHOLE.iter().zip(self.whole.iter().zip(&now));
        odd.extend(others.filter(|(_, (one, other))| one != other).map(|(name, _)| Odd::of_file(name)));
        odd
    }
}
