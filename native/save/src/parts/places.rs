// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Where a change belongs: the boards that it touches, before and after.

use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::value::Value;

use super::{id, is_of_a_component, kind, layers, main_of, way};
use crate::state::State;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Place {
    /// What others need.
    First,
    /// A board of a page.
    Board(Uuid, Uuid),
    /// The page itself.
    Page(Uuid),
    /// The file itself.
    File,
}

fn board(state: &State, page: Uuid, layer: Uuid) -> Option<Place> {
    let layers = layers(state, page)?;
    if !layers.contains(layer) {
        return None;
    }
    Some(way(layers, layer).first().map_or(Place::Page(page), |board| Place::Board(page, *board)))
}

/// Without repeating.
fn both(states: [&State; 2], page: Uuid, layer: Uuid) -> Vec<Place> {
    let mut places: Vec<_> = states.into_iter().filter_map(|state| board(state, page, layer)).collect();
    places.dedup();
    places
}

pub fn places(before: &State, after: &State, change: &Value) -> Vec<Place> {
    let (kind, page) = (kind(change), change.get(kw::PAGE_ID).as_uuid());
    let found = match (kind, page, id(change)) {
        ("mod-obj" | "add-obj" | "del-obj", Some(page), Some(id)) => both([before, after], page, id),
        ("add-page", ..) => vec![Place::First],
        (kind, _, Some(id)) if is_of_a_component(kind) => {
            let of = |state| main_of(state, id).map(|(page, main)| both([before, after], page, main));
            let mut found = [after, before].into_iter().filter_map(of);
            found.find(|places| !places.is_empty()).unwrap_or_default()
        }
        (_, Some(page), _) => vec![Place::Page(page)],
        _ => Vec::new(),
    };
    if found.is_empty() { vec![Place::File] } else { found }
}
