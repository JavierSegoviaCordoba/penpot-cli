// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A save that is too big goes in parts. Each part is a set of whole boards (a board and everything inside), small enough, and leaves a file that is right
//! for Penpot by itself. The parts one after another give exactly what the whole gives. A board that alone is bigger than that is cut inside, by its
//! sections. One change that is bigger goes alone. It is `penpot-cli.parts`.

mod check;
mod groups;
mod places;
mod sections;
mod sides;
mod split;
mod tree;

pub use check::why_not;
pub use split::split;

use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::value::Value;

use crate::state::State;

/// The type of a change.
fn kind(change: &Value) -> &'static str {
    change.get(kw::TYPE).as_keyword().map_or("", |kind| kind.name())
}

fn id(change: &Value) -> Option<Uuid> {
    change.get(kw::ID).as_uuid()
}

fn layers(state: &State, page: Uuid) -> Option<&Objects> {
    Some(&state.page(page)?.layers)
}

/// Where the main of a component is: its page and its layer.
fn main_of(state: &State, component: Uuid) -> Option<(Uuid, Uuid)> {
    let component = state.entry(kw::COMPONENTS, component);
    component
        .get(kw::MAIN_INSTANCE_PAGE)
        .as_uuid()
        .zip(component.get(kw::MAIN_INSTANCE_ID).as_uuid())
}

fn is_of_a_component(kind: &str) -> bool {
    matches!(
        kind,
        "add-component" | "mod-component" | "del-component" | "restore-component" | "purge-component"
    )
}

/// The layers from the board of the page down to this one, both counted. Empty for the root, and for one that is not there.
fn way(layers: &Objects, id: Uuid) -> Vec<Uuid> {
    let parent = |id: &Uuid| layers.get(*id).and_then(|layer| layer.parent_id());
    let is_inside = |id: &Uuid| *id != Uuid::ZERO && layers.contains(*id);
    let first = Some(id).filter(is_inside);
    // What is inside of itself does not end.
    let mut way: Vec<_> = std::iter::successors(first, |id| parent(id).filter(is_inside)).take(500).collect();
    way.reverse();
    way
}
