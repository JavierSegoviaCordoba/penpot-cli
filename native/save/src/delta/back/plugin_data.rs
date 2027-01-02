// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What plugins keep in one place, key by key, and the changes that write it.

use penpot_sync_engine::cljs::{Keyword, kw};
use penpot_sync_engine::value::{Map, Value};

use super::{Back, Conflict, How, change, key};
use crate::delta::Delta;
use crate::state::State;

/// A namespace and a key in it.
type Place = (Value, Value);

fn places<'a>(all: impl IntoIterator<Item = &'a Value>) -> Vec<Place> {
    let mut places = Vec::new();
    for space in all.into_iter().filter_map(Value::as_map).flat_map(Map::iter) {
        for (name, _) in space.1.as_map().into_iter().flat_map(Map::iter) {
            let place = (space.0.clone(), name.clone());
            if !places.contains(&place) {
                places.push(place);
            }
        }
    }
    places
}

fn at(data: &Value, (space, name): &Place) -> Value {
    let space = data.as_map().and_then(|data| data.find(space));
    space
        .and_then(Value::as_map)
        .and_then(|names| names.find(name))
        .cloned()
        .unwrap_or_default()
}

fn put(data: &Value, (space, name): &Place, value: Value) -> Value {
    let mut all = data.as_map().cloned().unwrap_or_default();
    let mut names = all.get(space.clone()).as_map().cloned().unwrap_or_default();
    match value {
        Value::Nil => names.remove(name),
        value => names.insert(name.clone(), value),
    }
    all.insert(space.clone(), Value::Map(names.into()));
    Value::Map(all.into())
}

/// `now` with the keys that went from `before` to `after` put back, and the names of the ones that somebody else changed.
pub fn back(before: &Value, after: &Value, now: &Value, marks: Option<&Value>) -> (Value, Vec<String>) {
    let (mut data, mut odd) = (now.clone(), Vec::new());
    let of_space = |data: &Value, space: &Value| data.as_map().map(|data| data.get(space.clone()).clone()).unwrap_or_default();
    for place in places([before, after]) {
        let (old, new, there) = (at(before, &place), at(after, &place), at(now, &place));
        let changed = of_space(before, &place.0) != of_space(after, &place.0);
        let mark = marks.filter(|_| changed).map(|marks| at(marks, &place)).unwrap_or_default();
        if mark.truthy() {
            data = put(&data, &place, mark);
        } else if old == new || there == old {
        } else if there != new {
            let name = |value: &Value| value.as_keyword().map(Keyword::name).or(value.as_text()).unwrap_or_default().to_owned();
            odd.push(format!("{} {}", last_part(&name(&place.0)), name(&place.1)));
        } else {
            data = put(&data, &place, old);
        }
    }
    (data, odd)
}

/// `name` of ClojureScript: without the namespace.
fn last_part(name: &str) -> &str {
    name.split_once('/').map_or(name, |(_, last)| last)
}

/// The changes that take the data of one place from `now` to `target`.
pub fn changes(place: &[(Keyword, Value)], now: &Value, target: &Value) -> Vec<Value> {
    let in_target = |(space, _): &Place| target.as_map().is_some_and(|target| target.find(space).is_some());
    let of_one = |at_place: Place| {
        let value = at(target, &at_place);
        if value == at(now, &at_place) {
            return None;
        }
        let (space, name) = at_place;
        let said = [(key("namespace"), space), (kw::KEY, name), (key("value"), value)];
        Some(change("set-plugin-data", place.iter().cloned().chain(said)))
    };
    places([target, now]).into_iter().filter(in_target).filter_map(of_one).collect()
}

impl Delta {
    /// The data that plugins keep in the file itself.
    pub(super) fn back_plugin_data(&self, now: &State, how: How, back_: &mut Back) {
        let Some(pair) = self.whole_of("plugin-data") else { return };
        let marks = match how {
            How::Exact => None,
            How::Shared { marks } => marks,
        };
        let now = now.data(kw::PLUGIN_DATA);
        let (target, odd) = back(&pair.before, &pair.after, now, marks);
        let of_one = |odd: String| Conflict::of_file(format!("somebody changed the data of a plugin after: {odd}"));
        back_.conflicts.extend(odd.into_iter().map(of_one));
        let place = [(key("object-type"), key("file").into())];
        back_.changes.extend(changes(&place, now, &target));
    }
}
