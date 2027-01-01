// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Gives back their old numbers to the layers that only moved by rounding, or that nobody sees: `still` of `penpot-cli.history`. A write only
//! has what really changes after it.

mod unseen;

use std::sync::Arc;

use penpot_renderer::page::clean_layer;
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::model::{Files, Objects};
use penpot_sync_engine::value::{Shape, Value};
use rustc_hash::FxHashMap;

use crate::near::same;
use crate::open::Open;

/// A place is taken whole or not at all.
const PLACE: [Keyword; 8] = [
    kw::X,
    kw::Y,
    kw::WIDTH,
    kw::HEIGHT,
    kw::SELRECT,
    kw::POINTS,
    kw::TRANSFORM,
    kw::TRANSFORM_INVERSE,
];
/// How far a place can be and still be the same one, in points.
const PLACE_FAR: f64 = 0.05;
const FAR: f64 = 0.001;

/// A layer as it was and as it is.
type Pair<'a> = (&'a Arc<Shape>, &'a Arc<Shape>);
type Pairs<'a> = FxHashMap<Uuid, Pair<'a>>;

impl Open<'_> {
    /// How many layers got something back. The renderer is not told: this is the last thing that is done to a file.
    pub fn give_back(&mut self, before: &Files) -> usize {
        let Some(before) = before.get(&self.id) else {
            return 0;
        };
        let mut given = 0;
        for page in &mut self.pages {
            let Some(old) = before.page(page.id) else {
                continue;
            };
            let back = back(&old.objects, &page.objects);
            given += back.len();
            page.changed |= !back.is_empty();
            for layer in back {
                page.objects.set(layer.id(), layer);
            }
        }
        given
    }
}

/// The layers that get something back.
fn back(before: &Objects, after: &Objects) -> Vec<Shape> {
    let pairs: Pairs = after
        .ids()
        .filter_map(|id| Some((id, (before.get(id)?, after.get(id)?))))
        .filter(|(_, (old, new))| !Arc::ptr_eq(old, new) && old != new)
        .collect();
    let unseen = unseen::unseen(before, after, &pairs);
    let one = |(id, (old, new)): (&Uuid, &Pair)| {
        // A text gets no number back that would break its lines.
        let cleaned = (old.kind() == Some(kw::TEXT)).then(|| clean_layer(old)).flatten();
        let old = cleaned.as_ref().unwrap_or(old);
        let mut odd = unmoved(old, new);
        if unseen.contains(id) {
            odd.extend(place_of(old, None));
            odd.push(kw::POSITION_DATA);
            odd.retain(|key| old.get(*key) != new.get(*key));
        }
        if odd.is_empty() {
            return None;
        }
        let mut layer = new.as_ref().clone();
        odd.into_iter().for_each(|key| layer.set(key, old.get(key)));
        Some(layer)
    };
    pairs.iter().filter_map(one).collect()
}

/// What says where a layer is. A drawing says it in its content too.
fn place_of(layer: &Shape, other: Option<&Shape>) -> Vec<Keyword> {
    let is_drawing = |layer: &Shape| matches!(layer.get(kw::CONTENT), Value::Path(_));
    let mut place = PLACE.to_vec();
    if is_drawing(layer) || other.is_some_and(is_drawing) {
        place.push(kw::CONTENT);
    }
    place
}

/// The attributes that only have noise. What is not a place has to be the same to the last decimals.
fn unmoved(old: &Shape, new: &Shape) -> Vec<Keyword> {
    let left_out = [Keyword::new("modified-at"), kw::ID, Keyword::new("plugin-data")];
    let mut keys: Vec<Keyword> = old.attributes().into_iter().chain(new.attributes()).map(|(key, _)| key).collect();
    keys.sort_unstable();
    keys.dedup();
    keys.retain(|key| !left_out.contains(key) && old.get(*key) != new.get(*key));

    let place = place_of(old, Some(new));
    let near = place.iter().all(|key| same(&old.get(*key), &new.get(*key), PLACE_FAR));
    let noise = |key: &Keyword| {
        if place.contains(key) {
            return near;
        }
        if *key == kw::POSITION_DATA {
            // The places of the words follow from the text and its box.
            return near && same(&old.get(kw::CONTENT), &new.get(kw::CONTENT), FAR);
        }
        let was = old.get(*key);
        // Nothing where it was empty is noise; empty where there was nothing is how the page leaves it.
        !was.is_nil() && same(&was, &new.get(*key), FAR)
    };
    keys.retain(noise);
    keys
}

#[cfg(test)]
mod tests {
    use penpot_sync_engine::value::Rect;

    use super::*;

    fn layer(x: f64, opacity: f64) -> Shape {
        let rect = Rect {
            x,
            y: 0.0,
            width: 10.0,
            height: 10.0,
            x1: x,
            y1: 0.0,
            x2: x + 10.0,
            y2: 10.0,
        };
        let attributes = [(kw::X, x.into()), (kw::SELRECT, Value::from(rect)), (kw::OPACITY, opacity.into())];
        attributes.into_iter().collect()
    }

    #[test]
    fn a_place_comes_back_whole_and_other_numbers_stay() {
        let found = unmoved(&layer(5.0, 0.30), &layer(5.02, 0.33));
        assert!(found.contains(&kw::X) && found.contains(&kw::SELRECT));
        assert!(!found.contains(&kw::OPACITY));
    }

    #[test]
    fn what_moved_stays_where_it_is() {
        assert!(unmoved(&layer(5.0, 1.0), &layer(5.2, 1.0)).is_empty());
    }
}
