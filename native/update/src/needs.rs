// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What a file takes from a library that was not given: the update would be done as if it was empty.

use std::sync::Arc;

use anyhow::Result;
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::model::{File, Files};
use penpot_sync_engine::value::Shape;

use crate::stopped::Stopped;

/// Whether every component and every token of the file is in `files`.
pub fn check(file: &File, files: &Files) -> Result<()> {
    let is_away = |id: &Uuid| !files.contains_key(id);
    let source = file.data(Keyword::new("tokens-source")).as_uuid();
    if let Some(library) = source.filter(is_away) {
        return Err(Stopped::unsupported(format!(
            "its tokens are of the library {library}, which was not given"
        )));
    }
    let layers = file
        .containers()
        .flat_map(|container| container.objects.ids().filter_map(|id| container.objects.get(id)));
    let of = |layer: &Arc<Shape>| Some((layer.id(), layer.get(kw::COMPONENT_FILE).as_uuid().filter(is_away)?));
    let away: Vec<(Uuid, Uuid)> = layers.filter_map(of).collect();
    match away.first() {
        Some((layer, library)) => Err(Stopped::unsupported(format!(
            "{} copies, as {layer}, are of components of the library {library}, which was not given",
            away.len()
        ))),
        None => Ok(()),
    }
}
