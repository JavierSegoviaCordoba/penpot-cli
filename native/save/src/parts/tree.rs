// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What is wrong in the tree of a page: `check-geometry`, `check-parent-children` and `check-frame` of `app.common.files.validate`.

use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::value::Shape;
use rustc_hash::FxHashSet;

pub type Fault = (Uuid, &'static str);

fn has_geometry(layer: &Shape) -> bool {
    let is_drawn = matches!(layer.kind(), Some(kind) if kind == kw::PATH || kind == kw::BOOL);
    let keys = [kw::X, kw::Y, kw::WIDTH, kw::HEIGHT, kw::SELRECT, kw::POINTS];
    is_drawn || keys.iter().all(|key| !layer.get(*key).is_nil())
}

fn of_frame(layers: &Objects, layer: &Shape, parent: &Shape) -> Option<&'static str> {
    let Some(frame) = layer.frame_id().and_then(|frame| layers.get(frame)) else {
        return Some("it has no frame");
    };
    let is_frame = |layer: &Shape| layer.kind() == Some(kw::FRAME);
    let wanted = if is_frame(parent) { Some(parent.id()) } else { parent.frame_id() };
    (!is_frame(frame) || layer.frame_id() != wanted).then_some("it has another frame")
}

fn of_children(layers: &Objects, layer: &Shape) -> Option<&'static str> {
    let mut seen = FxHashSet::default();
    for child in layer.children() {
        if !seen.insert(*child) {
            return Some("it has the same layer twice");
        }
        match layers.get(*child) {
            None => return Some("it has a layer that is not there"),
            Some(child) if child.parent_id() != Some(layer.id()) => return Some("it has a layer of another one"),
            Some(_) => {}
        }
    }
    None
}

pub fn faults(layers: &Objects) -> FxHashSet<Fault> {
    let mut faults = FxHashSet::default();
    if !layers.contains(Uuid::ZERO) {
        faults.insert((Uuid::ZERO, "there is no root"));
    }
    let inside: FxHashSet<(Uuid, Uuid)> = layers
        .ids()
        .filter_map(|id| layers.get(id))
        .flat_map(|layer| layer.children().iter().map(|child| (layer.id(), *child)))
        .collect();
    for layer in layers.ids().filter_map(|id| layers.get(id)) {
        let id = layer.id();
        if !has_geometry(layer) {
            faults.insert((id, "it has no place"));
        }
        faults.extend(of_children(layers, layer).map(|what| (id, what)));
        let Some(parent) = layer.parent_id().and_then(|parent| layers.get(parent)) else {
            faults.insert((id, "it has no parent"));
            continue;
        };
        if id != Uuid::ZERO {
            if !inside.contains(&(parent.id(), id)) {
                faults.insert((id, "its parent does not have it"));
            }
            faults.extend(of_frame(layers, layer, parent).map(|what| (id, what)));
        }
    }
    faults
}
