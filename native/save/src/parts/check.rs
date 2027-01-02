// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Looks at the file after each part. What is wrong in the middle, and neither before nor after, is a fault of the cut.

use anyhow::Result;
use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::value::Value;
use rustc_hash::FxHashSet;

use super::sides::Joined;
use super::tree::{self, Fault};
use crate::delta::Delta;
use crate::state::State;

fn faults(state: &State, page: Uuid) -> FxHashSet<Fault> {
    state.page(page).map(|page| tree::faults(&page.layers)).unwrap_or_default()
}

fn pages_of(part: &[Value]) -> FxHashSet<Uuid> {
    let of = |change: &Value| {
        let page = change.get(kw::PAGE_ID).as_uuid();
        page.or_else(|| change.get(kw::PAGE).get(kw::ID).as_uuid())
    };
    part.iter().filter_map(of).collect()
}

/// Why these parts cannot go one after another, or `None` when they can.
pub fn why_not(before: &State, after: &State, parts: &[Vec<Value>], now: i64) -> Result<Option<String>> {
    let joined = Joined::of(before, after);
    let mut file = before.clone();
    for (at, part) in parts.iter().enumerate() {
        file.apply(part, now)?;
        for page in pages_of(part) {
            let (old, new) = (faults(before, page), faults(after, page));
            let odd = faults(&file, page).into_iter().find(|fault| !old.contains(fault) && !new.contains(fault));
            if let Some((layer, what)) = odd {
                let shape = file.page(page).and_then(|page| page.layers.get(layer).cloned());
                let name = shape
                    .and_then(|shape| Some(shape.get(kw::NAME).as_text()?.to_owned()))
                    .unwrap_or_default();
                return Ok(Some(format!("after part {}: {what}, in {name}", at + 1)));
            }
        }
        if !joined.is_whole(&file) {
            return Ok(Some(format!("after part {} some components would be half changed", at + 1)));
        }
    }
    let is_same = Delta::between(&file, after).is_exact();
    Ok((!is_same).then(|| "together the parts do not give the same file".into()))
}

#[cfg(test)]
mod tests {
    use penpot_sync_engine::cljs::{Keyword, Uuid};
    use penpot_sync_engine::value::{Rect, Shape};

    use super::*;

    const MAIN: u64 = 20;
    const COPY: u64 = 30;

    fn key(name: &str) -> Keyword {
        Keyword::new(name)
    }

    fn id(n: u64) -> Value {
        if n == 0 { Uuid::ZERO.into() } else { Uuid::numbered(n).into() }
    }

    fn layer(n: u64, parent: u64, inside: &[u64], more: &[(&str, Value)]) -> (Value, Value) {
        let mut layer: Shape = [
            (kw::ID, id(n)),
            (kw::NAME, "Layer".into()),
            (kw::TYPE, kw::FRAME.into()),
            (kw::PARENT_ID, id(parent)),
            (kw::FRAME_ID, id(parent)),
            (kw::SHAPES, Value::vector(inside.iter().map(|n| id(*n)).collect())),
            (kw::SELRECT, Rect::make(0.0, 0.0, 1.0, 1.0).into()),
            (kw::POINTS, Value::vector(vec![])),
        ]
        .into_iter()
        .chain([kw::X, kw::Y, kw::WIDTH, kw::HEIGHT].map(|key| (key, 1.0.into())))
        .collect();
        more.iter().for_each(|(name, value)| layer.set(key(name), value.clone()));
        (id(n), Value::Shape(layer.into()))
    }

    /// A page with the main of a component and a copy of it, each one in its board.
    fn file() -> State {
        let of_component = [("component-id", id(5)), ("component-file", id(1))];
        let main = [&of_component[..], &[("main-instance", true.into())]].concat();
        let copy = [&of_component[..], &[("shape-ref", id(MAIN + 1))]].concat();
        let layers = [
            layer(0, 0, &[MAIN, COPY], &[]),
            layer(MAIN, 0, &[MAIN + 1], &[]),
            layer(MAIN + 1, MAIN, &[], &main),
            layer(COPY, 0, &[COPY + 1], &[]),
            layer(COPY + 1, COPY, &[], &copy),
        ];
        let page = Value::map([
            (kw::ID, id(9)),
            (kw::OBJECTS, Value::Map(std::sync::Arc::new(layers.into_iter().collect()))),
        ]);
        let component = Value::map([(kw::ID, id(5)), (kw::MAIN_INSTANCE_ID, id(MAIN + 1)), (kw::MAIN_INSTANCE_PAGE, id(9))]);
        let one = |value| Value::Map(std::sync::Arc::new([value].into_iter().collect()));
        let data = Value::map([
            (kw::PAGES, Value::vector(vec![id(9)])),
            (kw::PAGES_INDEX, one((id(9), page))),
            (kw::COMPONENTS, one((id(5), component))),
        ]);
        State::read(&Value::map([(kw::ID, id(1)), (kw::DATA, data)])).unwrap()
    }

    fn set(layer: u64, name: &str, value: impl Into<Value>) -> Value {
        let operation = Value::map([(kw::TYPE, key("set").into()), (key("attr"), key(name).into()), (key("val"), value.into())]);
        Value::map([
            (kw::TYPE, key("mod-obj").into()),
            (kw::ID, id(layer)),
            (kw::PAGE_ID, id(9)),
            (key("operations"), Value::vector(vec![operation])),
        ])
    }

    fn why(changes: [Value; 2]) -> Option<String> {
        let before = file();
        let mut after = before.clone();
        after.apply(&changes, 1).unwrap();
        let parts = crate::parts::split(&before, &after, &changes, 1).unwrap();
        assert_eq!(parts.len(), 2);
        why_not(&before, &after, &parts, 1).unwrap()
    }

    #[test]
    fn what_no_component_looks_at_can_be_half_changed() {
        assert_eq!(why([set(MAIN + 1, "opacity", 0.5), set(COPY + 1, "opacity", 0.5)]), None);
    }

    #[test]
    fn a_main_and_its_copy_are_never_half_changed() {
        let why = why([set(MAIN + 1, "component-root", true), set(COPY + 1, "component-root", true)]);
        assert!(why.is_some_and(|why| why.contains("half changed")));
    }

    #[test]
    fn a_tree_is_never_broken_in_the_middle() {
        let empty = || Value::vector(vec![]);
        let before = file();
        let changes = [set(MAIN, "shapes", empty()), set(MAIN, "shapes", Value::vector(vec![id(MAIN + 1)]))];
        let parts = changes.map(|change| vec![change]);
        let why = why_not(&before, &before, &parts, 1).unwrap();
        assert!(why.is_some_and(|why| why.contains("its parent does not have it")));
    }
}
