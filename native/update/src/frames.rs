// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Moves and resizes layers without rounding, with everything that they have inside.

use anyhow::Result;
use penpot_checks::keep::outermost::Change;
use penpot_renderer::page::{Ask, Page, Rounding, Stage};
use penpot_sync_engine::cljs::Uuid;
use penpot_sync_engine::geom::{Modifiers, Resize};
use penpot_sync_engine::model::tree::with_children_ids;
use penpot_sync_engine::value::Matrix;

use crate::layers::Layers;

fn modifiers(change: &Change) -> Result<Modifiers> {
    let resized = match change.resize {
        Some((by, origin)) => Modifiers::default().with_resize(Resize {
            by,
            origin,
            transform: None,
            inverse: None,
        })?,
        None => Modifiers::default(),
    };
    Ok(resized.with_move(change.by)?)
}

/// `apply-wasm-modifiers` with the grid of points off. When nothing gets another size, the renderer is not asked.
pub fn change(stage: &mut Stage, layers: &mut Layers, changes: &[Change]) -> Result<()> {
    let wanted = changes.iter().map(|change| Ok((change.layer, modifiers(change)?)));
    modify(stage, layers, &wanted.collect::<Result<Vec<_>>>()?)
}

/// `apply-wasm-modifiers`, without rounding to whole points.
pub fn modify(stage: &mut Stage, layers: &mut Layers, wanted: &[(Uuid, Modifiers)]) -> Result<()> {
    let asked: Vec<Uuid> = wanted.iter().map(|(layer, _)| *layer).collect();
    let moved: Vec<(Uuid, Matrix)> = if wanted.iter().all(|(_, modifiers)| modifiers.only_moves()) {
        let inside = |(id, modifiers): &(Uuid, Modifiers)| {
            let matrix = modifiers.matrix();
            with_children_ids(layers.objects, *id).into_iter().map(move |id| (id, matrix))
        };
        wanted.iter().flat_map(inside).collect()
    } else {
        let ask = |(id, modifiers): &(Uuid, Modifiers)| {
            let ask = if modifiers.is_empty() {
                Ask::LayOut
            } else {
                Ask::Transform(modifiers.matrix())
            };
            (*id, ask)
        };
        stage.lay_out(&wanted.iter().map(ask).collect::<Vec<_>>(), Rounding::No)?
    };
    layers.transform(&asked, &moved)?;
    stage.update(layers.objects)
}
