// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The layers of a page as ClojureScript walks them: the faults go in that order.

use std::sync::Arc;

use penpot_sync_engine::cljs::Uuid;
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::value::Shape;

pub fn in_order(objects: &Objects) -> Vec<(Uuid, &Arc<Shape>)> {
    let map = objects.to_map();
    let entries = map.walk().unwrap_or_else(|| map.iter().collect());
    entries
        .into_iter()
        .filter_map(|(id, _)| id.as_uuid().and_then(|id| Some((id, objects.get(id)?))))
        .collect()
}
