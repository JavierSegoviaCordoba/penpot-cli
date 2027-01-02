// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Whether what the components join is all as before or all as after, in the middle of a cut save.
//!
//! What `app.common.files.validate` says of the components, the copies and the variants comes from a board, from the components that it uses and from the
//! boards of their mains, and of them only from the attributes that are here. When none of them changes, or all of them are on the same side, what it would say
//! is what it says of the file before or after. So this asks for more than that validator, and never for less.

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::value::{Shape, Value};
use rustc_hash::{FxHashMap, FxHashSet};

use super::{main_of, way};
use crate::state::State;

/// What counts of a layer.
const OF_A_LAYER: [&str; 15] = [
    "id",
    "type",
    "parent-id",
    "frame-id",
    "shapes",
    "main-instance",
    "component-root",
    "component-id",
    "component-file",
    "shape-ref",
    "touched",
    "variant-id",
    "variant-name",
    "is-variant-container",
    "name",
];
/// And of a component.
const OF_A_COMPONENT: [&str; 8] = [
    "name",
    "path",
    "main-instance-id",
    "main-instance-page",
    "deleted",
    "objects",
    "variant-id",
    "variant-properties",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Thing {
    Board(Uuid, Uuid),
    Component(Uuid),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Side {
    is_before: bool,
    is_after: bool,
}

impl Side {
    fn add(&mut self, other: Self) {
        self.is_before |= other.is_before;
        self.is_after |= other.is_after;
    }

    fn is_mixed(self) -> bool {
        self.is_before && self.is_after
    }
}

/// A name counts only where the components look at it.
fn counts(layer: &Shape, key: Keyword) -> bool {
    key != kw::NAME
        || ["main-instance", "variant-id", "is-variant-container"]
            .iter()
            .any(|name| layer.get(Keyword::new(name)).truthy())
}

fn is_same_layer(one: Option<&Shape>, other: Option<&Shape>) -> bool {
    let (Some(one), Some(other)) = (one, other) else {
        return one.is_none() && other.is_none();
    };
    OF_A_LAYER
        .iter()
        .map(|name| Keyword::new(name))
        .all(|key| !(counts(one, key) || counts(other, key)) || one.get(key) == other.get(key))
}

fn is_same_component(one: &Value, other: &Value) -> bool {
    let is_same = |name: &&str| one.get(Keyword::new(name)) == other.get(Keyword::new(name));
    one.is_nil() == other.is_nil() && OF_A_COMPONENT.iter().all(|name| is_same(&name))
}

/// `None` when it does not change.
fn side<T>(before: T, after: T, now: T, is_same: impl Fn(&T, &T) -> bool) -> Option<Side> {
    if is_same(&before, &after) {
        return (!is_same(&before, &now)).then_some(Side {
            is_before: true,
            is_after: true,
        });
    }
    let (is_before, is_after) = (is_same(&before, &now), is_same(&after, &now));
    Some(if is_before || is_after {
        Side { is_before, is_after }
    } else {
        Side {
            is_before: true,
            is_after: true,
        }
    })
}

/// What changes between the two ends, and what each thing uses.
pub struct Joined<'a> {
    before: &'a State,
    after: &'a State,
    /// The layers that change in something that counts, with their boards of before and after.
    layers: Vec<(Uuid, Uuid, Vec<Thing>)>,
    components: Vec<Uuid>,
    uses: FxHashSet<(Thing, Thing)>,
}

fn board(state: &State, page: Uuid, layer: Uuid) -> Option<Thing> {
    let layers = &state.page(page)?.layers;
    let board = way(layers, layer).first().copied().unwrap_or(Uuid::ZERO);
    layers.contains(layer).then_some(Thing::Board(page, board))
}

fn layer(state: &State, page: Uuid, id: Uuid) -> Option<&Shape> {
    state.page(page)?.layers.get(id).map(AsRef::as_ref)
}

/// The board of a layer uses its component, and the board of the main of it.
fn uses_of(state: &State, uses: &mut FxHashSet<(Thing, Thing)>) {
    for page in state.pages() {
        for shape in page.layers.ids().filter_map(|id| page.layers.get(id)) {
            let Some(component) = shape.get(kw::COMPONENT_ID).as_uuid() else {
                continue;
            };
            let Some(own) = board(state, page.id, shape.id()) else { continue };
            uses.insert((own, Thing::Component(component)));
            let main = main_of(state, component).and_then(|(page, main)| board(state, page, main));
            uses.extend(main.map(|main| (own, main)));
        }
    }
    let components = state.data(kw::COMPONENTS).as_map();
    for id in components.into_iter().flat_map(|all| all.iter()).filter_map(|(id, _)| id.as_uuid()) {
        let main = main_of(state, id).and_then(|(page, main)| board(state, page, main));
        uses.extend(main.map(|main| (Thing::Component(id), main)));
    }
}

impl<'a> Joined<'a> {
    pub fn of(before: &'a State, after: &'a State) -> Self {
        let mut uses = FxHashSet::default();
        let mut layers = Vec::new();
        let pages: FxHashSet<Uuid> = [before, after].iter().flat_map(|state| state.pages()).map(|page| page.id).collect();
        for page in pages {
            let all = |state: &State| state.page(page).map(|page| page.layers.ids().collect::<Vec<_>>()).unwrap_or_default();
            let ids: FxHashSet<Uuid> = all(before).into_iter().chain(all(after)).collect();
            // The root only has boards: its tree is looked at apart.
            let changed = ids
                .into_iter()
                .filter(|id| *id != Uuid::ZERO && !is_same_layer(layer(before, page, *id), layer(after, page, *id)));
            layers.extend(changed.map(|id| {
                let boards = [before, after].into_iter().filter_map(|state| board(state, page, id));
                (page, id, boards.collect())
            }));
        }
        uses_of(before, &mut uses);
        uses_of(after, &mut uses);
        let all = |state: &State| {
            state
                .data(kw::COMPONENTS)
                .as_map()
                .into_iter()
                .flat_map(|all| all.iter().filter_map(|(id, _)| id.as_uuid()))
                .collect::<Vec<_>>()
        };
        let components: FxHashSet<Uuid> = all(before).into_iter().chain(all(after)).collect();
        let changed = components
            .into_iter()
            .filter(|id| !is_same_component(before.entry(kw::COMPONENTS, *id), after.entry(kw::COMPONENTS, *id)));
        Self {
            components: changed.collect(),
            before,
            after,
            layers,
            uses,
        }
    }

    /// Whether everything that the components join is on one side.
    pub fn is_whole(&self, now: &State) -> bool {
        let mut sides: FxHashMap<Thing, Side> = FxHashMap::default();
        for (page, id, boards) in &self.layers {
            let of = |state| layer(state, *page, *id);
            let Some(side) = side(of(self.before), of(self.after), of(now), |one, other| is_same_layer(*one, *other)) else {
                continue;
            };
            boards.iter().for_each(|board| sides.entry(*board).or_default().add(side));
        }
        for id in &self.components {
            let of = |state: &'a State| state.entry(kw::COMPONENTS, *id);
            let there = now.entry(kw::COMPONENTS, *id);
            let side = side(of(self.before), of(self.after), there, |one, other| is_same_component(one, other));
            side.into_iter()
                .for_each(|side| sides.entry(Thing::Component(*id)).or_default().add(side));
        }
        let pairs = self.uses.iter().filter_map(|(one, other)| {
            let mut both = *sides.get(one)?;
            both.add(*sides.get(other)?);
            Some(both)
        });
        !sides.values().copied().chain(pairs).any(Side::is_mixed)
    }
}
