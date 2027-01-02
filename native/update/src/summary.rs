// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What an update does to a file, for a person: the layers that have another size, place, words or tokens. `report` of work.cljs says it of any other change.

use penpot_sync_engine::cljs::{Keyword, kw};
use penpot_sync_engine::model::{File, Objects};
use penpot_sync_engine::value::{Shape, Value};
use serde_json::{Value as Json, json};

use crate::json::plain;
use crate::open::Open;

/// How many of each list are said.
const MOST: usize = 60;
/// A smaller step is not seen.
const SEEN: f64 = 0.6;

#[derive(Default)]
struct Summary {
    new: usize,
    gone: usize,
    only_moved: usize,
    resized_count: usize,
    resized: Vec<Json>,
    texts: Vec<Json>,
    hidden: Vec<Json>,
    tokens: Vec<Json>,
}

fn add(list: &mut Vec<Json>, what: Json) {
    if list.len() < MOST {
        list.push(what);
    }
}

fn frame(layer: &Shape) -> [f64; 4] {
    let round = |number: f64| (number * 10.0).round() / 10.0;
    layer
        .selrect()
        .map_or([0.0; 4], |frame| [frame.x, frame.y, frame.width, frame.height].map(round))
}

fn words(layer: &Shape) -> Option<String> {
    let mut all = String::new();
    (layer.kind() == Some(kw::TEXT)).then(|| gather(&layer.get(kw::CONTENT), &mut all))?;
    Some(all)
}

fn gather(node: &Value, all: &mut String) {
    all.push_str(node.get(Keyword::new("text")).as_text().unwrap_or_default());
    for child in node.get(kw::CHILDREN).items().unwrap_or_default() {
        gather(child, all);
    }
}

/// The ones of `some` that are not so in `other`.
fn apart(some: &Value, other: &Value, is_gone: bool) -> Json {
    let Some(tokens) = some.as_map() else { return json!({}) };
    let is_there = |(key, value): &&(Value, Value)| {
        let other = key.as_keyword().map(|key| other.get(key)).unwrap_or_default();
        if is_gone { other.is_nil() } else { other != *value }
    };
    let found = tokens.iter().filter(is_there).cloned();
    plain(&Value::map(found.filter_map(|(key, value)| Some((key.as_keyword()?, value)))))
}

impl Summary {
    fn compare(&mut self, was: &Shape, now: &Shape) {
        let name = plain(&was.get(kw::NAME));
        let (from, to) = (frame(was), frame(now));
        let is_far = |one: usize, other: usize| [one, other].iter().any(|i| (from[*i] - to[*i]).abs() > SEEN);
        if is_far(2, 3) {
            self.resized_count += 1;
            add(&mut self.resized, json!({ "name": name, "from": from, "to": to }));
        } else if is_far(0, 1) {
            self.only_moved += 1;
        }
        let (old, new) = (words(was), words(now));
        if old != new {
            add(&mut self.texts, json!({ "name": name, "from": old, "to": new }));
        }
        let is_hidden = |layer: &Shape| layer.get(Keyword::new("hidden")).truthy();
        if is_hidden(was) != is_hidden(now) {
            add(&mut self.hidden, json!({ "name": name, "hidden": is_hidden(now) }));
        }
        let tokens = |layer: &Shape| layer.get(Keyword::new("applied-tokens"));
        let (old, new) = (tokens(was), tokens(now));
        if old != new {
            add(
                &mut self.tokens,
                json!({ "name": name, "new": apart(&new, &old, false), "lost": apart(&old, &new, true) }),
            );
        }
    }

    fn page(&mut self, was: &Objects, now: &Objects) {
        self.gone += was.ids().filter(|id| !now.contains(*id)).count();
        for id in now.ids() {
            match (was.get(id), now.get(id)) {
                (Some(was), Some(now)) if was != now => self.compare(was, now),
                (None, _) => self.new += 1,
                _ => {}
            }
        }
    }
}

pub fn of(open: &Open, before: &File) -> Json {
    let mut all = Summary::default();
    for page in open.pages.iter().filter(|page| page.changed) {
        if let Some(was) = before.page(page.id) {
            all.page(&was.objects, &page.objects);
        }
    }
    json!({
        "file": plain(&before.value.get(kw::NAME)), "new": all.new, "gone": all.gone, "only-moved": all.only_moved, "resized-count": all.resized_count,
        "resized": all.resized, "texts": all.texts, "hidden": all.hidden, "tokens": all.tokens,
    })
}
