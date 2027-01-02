// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The components that a commit changes: `components-changed` of `app.common.files.changes`.

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::component::{component_of, is_main, synced};
use penpot_sync_engine::model::tree::with_parents;
use penpot_sync_engine::model::{Action, Change, ContainerId, Objects, Operation};
use penpot_sync_engine::value::{Shape, ordered};
use rustc_hash::FxHashSet;

/// A set with no more than these is walked as it was made.
pub const SMALL_SET: usize = 8;

/// A set of ids in the order in which ClojureScript walks it.
#[derive(Default)]
pub struct Ids {
    seen: FxHashSet<Uuid>,
    ids: Vec<Uuid>,
}

impl Extend<Uuid> for Ids {
    fn extend<T: IntoIterator<Item = Uuid>>(&mut self, ids: T) {
        for id in ids {
            if self.seen.insert(id) {
                self.ids.push(id);
            }
        }
    }
}

impl Ids {
    pub fn in_order(self) -> Vec<Uuid> {
        let hashed = self.ids.len() > SMALL_SET;
        ordered(self.ids.iter().copied(), hashed, |id| Some(id.hash_code())).unwrap_or(self.ids)
    }
}

/// `component-attr?`
fn follows(attribute: Keyword) -> bool {
    synced(attribute) || [kw::SHAPE_REF, kw::APPLIED_TOKENS, kw::COMPONENT_ID, kw::COMPONENT_FILE].contains(&attribute)
}

/// The components whose main is this layer or has it inside.
fn around(objects: &Objects, id: Uuid) -> impl Iterator<Item = Uuid> + '_ {
    let mains = with_parents(objects, id).filter(|layer| is_main(layer));
    mains.filter_map(|layer| component_of(layer))
}

fn changes_a_copy(before: &Shape, after: &Shape) -> bool {
    let other = |one: &Shape, two: &Shape| one.attributes().iter().any(|(key, value)| follows(*key) && two.get(*key) != *value);
    other(before, after) || other(after, before)
}

/// Of the layers that an `update-shapes` changed.
pub fn of_layers(before: &Objects, after: &Objects, layers: &[Uuid]) -> Vec<Uuid> {
    let mut components = Ids::default();
    for id in layers {
        if let (Some(one), Some(two)) = (before.get(*id), after.get(*id))
            && changes_a_copy(one, two)
        {
            components.extend(around(before, *id));
        }
    }
    components.in_order()
}

/// Of some changes. `before`: the layers of each page before all of them.
pub fn of_changes<'a>(before: impl Fn(Uuid) -> Option<&'a Objects>, changes: &[Change]) -> Vec<Uuid> {
    let mut components = Ids::default();
    for change in changes {
        let follows = |operation: &Operation| matches!(operation, Operation::Set { attribute, .. } if follows(*attribute));
        let before = match change.container {
            ContainerId::Page(page) => before(page),
            // A deleted component changes itself, and nothing else that happens in it counts.
            ContainerId::Component(id) => {
                let changed = matches!(&change.action, Action::Modify { operations, .. } if operations.iter().any(follows));
                components.extend(changed.then_some(id));
                continue;
            }
        };
        let Some(before) = before else { continue };
        match &change.action {
            Action::Modify { id, operations } => {
                if operations.iter().any(follows) {
                    components.extend(around(before, *id));
                }
            }
            Action::Add { parent_id: Some(id), .. } | Action::Delete { id, .. } => components.extend(around(before, *id)),
            Action::Move { parent_id, shapes, .. } => {
                components.extend(around(before, *parent_id));
                let parents = shapes.iter().filter_map(|id| before.get(*id)?.parent_id());
                parents.for_each(|parent| components.extend(around(before, parent)));
            }
            Action::Add { .. } | Action::Reorder { .. } | Action::Register { .. } => {}
        }
    }
    components.in_order()
}
