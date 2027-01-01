// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A page that changes as the program with the code of Penpot does for a check (`apply-modifiers` of `penpot-cli.engine`): the layers that move by more
//! than what 32 bits leave, and the groups that they are in. What a real update does is in the engine.

use std::collections::BTreeMap;
use std::sync::Arc;

use penpot_renderer::page::clean_layer;
use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::geom::{apply_transform, update_group, update_mask};
use penpot_sync_engine::model::{Objects, tree};
use penpot_sync_engine::value::{Matrix, Point, Shape};

const ROUNDING: f64 = 0.005;

pub fn apply(page: &mut Objects, moved: &[(Uuid, Matrix)]) {
    let mut ids = Vec::new();
    for (id, matrix) in moved {
        let mut layer = page.get(*id).unwrap().clone();
        if moves(&layer, matrix) {
            apply_transform(Arc::make_mut(&mut layer), matrix).unwrap();
            page.set(*id, layer);
            ids.push(*id);
        }
    }
    let groups = resize_groups(page, &ids);
    for id in ids.into_iter().chain(groups) {
        if let Some(cleaned) = clean_layer(page.get(id).unwrap()) {
            page.set(id, cleaned);
        }
    }
}

fn moves(layer: &Shape, matrix: &Matrix) -> bool {
    let rect = layer.selrect().unwrap();
    let corners = [Point::new(rect.x, rect.y), Point::new(rect.x + rect.width, rect.y + rect.height)];
    let far = corners.map(|corner| corner.transform(matrix).minus(corner));
    far.iter().any(|by| by.x.abs() > ROUNDING || by.y.abs() > ROUNDING)
}

/// `resize-parents` of `app.common.files.changes-builder`, the inner ones first.
pub fn resize_groups(page: &mut Objects, ids: &[Uuid]) -> Vec<Uuid> {
    let mut groups = BTreeMap::new();
    for id in ids {
        for group in tree::with_parents(page, *id).filter(|layer| layer.kind() == Some(kw::GROUP)) {
            groups.insert((usize::MAX - tree::parent_ids(page, group.id()).len(), group.id().as_u128()), group.id());
        }
    }
    let groups: Vec<_> = groups.into_values().collect();
    for id in &groups {
        let mut group = page.get(*id).unwrap().clone();
        let children: Vec<_> = group.children().iter().filter_map(|child| page.get(*child).cloned()).collect();
        let changed = Arc::make_mut(&mut group);
        if changed.has(kw::MASKED_GROUP) {
            update_mask(changed, &children[0]).unwrap();
        } else {
            update_group(changed, &children).unwrap();
        }
        page.set(*id, group);
    }
    groups
}
