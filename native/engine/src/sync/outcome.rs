// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The file with the changes in it, and the boards that need their layout afterwards: `process-changes` and `frames-changed` of `app.common.files.changes`.

use rustc_hash::FxHashMap;

use crate::apply::apply;
use crate::cljs::{Uuid, kw};
use crate::component::{component_of, component_shape, is_main, synced};
use crate::model::tree::{is_kind, with_parents};
use crate::model::{Action, Change, Container, ContainerId, File, Objects, Operation};
use crate::refused::Result;
use crate::value::Value;

pub struct Outcome {
    /// The `:data` of the file.
    pub data: Value,
    /// A page and a board of it, without repeated ones.
    pub frames: Vec<(Uuid, Uuid)>,
}

pub fn outcome(file: &File, changes: &[Change], now: i64) -> Result<Outcome> {
    let mut containers: Vec<Container> = file.containers().chain(file.old_components()).cloned().collect();
    let places: FxHashMap<ContainerId, usize> = containers.iter().enumerate().map(|(at, container)| (container.id, at)).collect();
    let mut touched = Vec::new();
    for change in changes {
        let Some(at) = places.get(&change.container) else { continue };
        if apply(&mut containers[*at].objects, &change.action)?
            && let Action::Modify { id, .. } = change.action
            && !touched.contains(&(*at, id))
        {
            touched.push((*at, id));
        }
    }
    let modified: Vec<Uuid> = touched.into_iter().filter_map(|(at, id)| modified(&containers[at], id)).collect();
    containers.retain(|container| container.objects.changed().next().is_some());
    Ok(Outcome {
        data: file.with_objects(&containers, &modified, now),
        frames: frames(file, changes),
    })
}

/// `process-touched-change`: the component that is another one because this layer changed.
fn modified(container: &Container, id: Uuid) -> Option<Uuid> {
    let root = container
        .objects
        .get(id)
        .and_then(|shape| component_shape(&container.objects, shape, true))
        .filter(|root| is_main(root));
    match (root, container.id) {
        (Some(root), _) => component_of(root),
        (None, ContainerId::Component(id)) => Some(id),
        (None, ContainerId::Page(_)) => None,
    }
}

/// `frames-changed` of each change, over the file as it was.
pub fn frames(file: &File, changes: &[Change]) -> Vec<(Uuid, Uuid)> {
    let mut seen = rustc_hash::FxHashSet::default();
    let mut frames = Vec::new();
    for change in changes {
        let ContainerId::Page(page) = change.container else { continue };
        let Some(container) = file.page(page) else { continue };
        for frame in starts(&change.action).into_iter().flat_map(|id| boards(&container.objects, id)) {
            if seen.insert((page, frame)) {
                frames.push((page, frame));
            }
        }
    }
    frames
}

fn starts(action: &Action) -> Option<Uuid> {
    let is_synced = |operation: &Operation| matches!(operation, Operation::Set { attribute, .. } if synced(*attribute));
    match action {
        Action::Modify { id, operations } => operations.iter().any(is_synced).then_some(*id),
        Action::Add { parent_id, .. } => *parent_id,
        Action::Delete { id, .. } => Some(*id),
        Action::Move { parent_id, .. } | Action::Reorder { parent_id, .. } => Some(*parent_id),
        Action::Register { .. } => None,
    }
}

/// `parents-frames`.
fn boards(objects: &Objects, id: Uuid) -> impl Iterator<Item = Uuid> {
    with_parents(objects, id)
        .filter(|shape| is_kind(shape, kw::FRAME))
        .map(|shape| shape.id())
}
