// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Where a change belongs inside a board that is cut.

use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::value::Value;

use super::{id, is_of_a_component, kind, layers, main_of, way};
use crate::state::State;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Section {
    /// The layers above are made before what goes inside.
    Start,
    /// The layer of this depth that has it inside.
    Inside(Uuid),
    /// In a copy, the layer that goes and the one that comes in its place are one thing.
    Swapped(Uuid),
    /// The size of the layers above and the order of what they have, when it is all there.
    End,
}

struct Cut<'a> {
    states: [&'a State; 2],
    depth: usize,
    above: Section,
}

impl Cut<'_> {
    fn in_state(&self, state: &State, page: Uuid, layer: Uuid) -> Vec<Section> {
        let Some(there) = layers(state, page) else { return Vec::new() };
        let way = way(there, layer);
        if way.is_empty() {
            return Vec::new();
        }
        let Some(top) = way.get(self.depth) else { return vec![self.above] };
        let mut places = vec![Section::Inside(*top)];
        let [is_before, is_after] = self.states.map(|state| layers(state, page).is_some_and(|layers| layers.contains(*top)));
        let parent = there.get(*top).and_then(|top| top.parent_id()).and_then(|parent| there.get(parent));
        if let Some(parent) = parent.filter(|parent| parent.shape_ref().is_some() && is_before != is_after) {
            places.push(Section::Swapped(parent.id()));
        }
        places
    }

    fn of(&self, page: Uuid, layer: Uuid) -> Vec<Section> {
        let mut places: Vec<Section> = Vec::new();
        for place in self.states.iter().flat_map(|state| self.in_state(state, page, layer)) {
            if !places.contains(&place) {
                places.push(place);
            }
        }
        places
    }
}

pub fn sections(before: &State, after: &State, depth: usize, change: &Value) -> Vec<Section> {
    let kind = kind(change);
    let is_new = matches!(kind, "add-obj" | "add-component");
    let cut = Cut {
        states: [before, after],
        depth,
        above: if is_new { Section::Start } else { Section::End },
    };
    let found = match (kind, change.get(kw::PAGE_ID).as_uuid(), id(change)) {
        ("mod-obj" | "add-obj" | "del-obj", Some(page), Some(id)) => cut.of(page, id),
        (kind, _, Some(id)) if is_of_a_component(kind) => {
            let mut found = [after, before].into_iter().filter_map(|state| main_of(state, id));
            found
                .find_map(|(page, main)| Some(cut.of(page, main)).filter(|places| !places.is_empty()))
                .unwrap_or_default()
        }
        _ => Vec::new(),
    };
    if found.is_empty() { vec![Section::End] } else { found }
}
