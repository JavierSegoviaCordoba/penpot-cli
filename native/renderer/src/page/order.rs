// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The layers of a page, always in the same order.

use std::collections::HashSet;

use penpot_sync_engine::cljs::Uuid;
use penpot_sync_engine::model::{Objects, tree};

/// From the root, each layer before the ones inside of it, as the page of Penpot gives them to the renderer (`shapes-in-tree-order`).
/// What is in the list of no layer is not here: the renderer would not reach it either.
pub fn in_tree_order(objects: &Objects) -> Vec<Uuid> {
    let mut seen = HashSet::new();
    let mut ids = tree::with_children_ids(objects, Uuid::ZERO);
    ids.retain(|id| objects.contains(*id) && seen.insert(*id));
    ids
}
