// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What `generate-update-shapes` does in the grids among the layers that it wrote: their layers go to their cells, and take the order of them.

use super::apply;
use crate::cljs::{Uuid, kw};
use crate::component::{has_layout, in_copy};
use crate::grid::{assign_positions, in_cell_order};
use crate::model::{Action, Objects, Operation};
use crate::refused::Result;

/// `ids`: the layers that were written. Says whether something changed.
pub fn settle_grids(objects: &mut Objects, ids: &[Uuid]) -> Result<bool> {
    let is_grid = |id: &&Uuid| objects.get(**id).is_some_and(|layer| has_layout(layer, kw::GRID));
    let grids: Vec<Uuid> = ids.iter().filter(is_grid).copied().collect();
    let mut changed = false;
    for id in &grids {
        let Some(layer) = objects.get(*id).cloned() else { continue };
        let mut settled = layer.as_ref().clone();
        assign_positions(&mut settled, objects)?;
        let cells = settled.get(kw::LAYOUT_GRID_CELLS);
        if cells != layer.get(kw::LAYOUT_GRID_CELLS) {
            let operations = vec![Operation::Set {
                attribute: kw::LAYOUT_GRID_CELLS,
                value: cells,
                ignore_touched: None,
                ignore_geometry: None,
            }];
            apply(objects, &Action::Modify { id: *id, operations })?;
            changed = true;
        }
    }
    for id in grids {
        changed |= order_grid(objects, id)?;
    }
    Ok(changed)
}

/// Whether the order of a grid is written, also when it is the same one.
pub fn writes_order(objects: &Objects, ids: &[Uuid]) -> bool {
    let is_free_grid = |id: &Uuid| objects.get(*id).is_some_and(|layer| has_layout(layer, kw::GRID) && !in_copy(layer));
    ids.iter().any(is_free_grid)
}

/// `reorder-grid-children`. The layers of a copy go as the ones of its component.
pub fn order_grid(objects: &mut Objects, id: Uuid) -> Result<bool> {
    let Some(grid) = objects.get(id).filter(|grid| has_layout(grid, kw::GRID) && !in_copy(grid)) else {
        return Ok(false);
    };
    let (before, mut shapes) = (grid.children().to_vec(), in_cell_order(grid)?);
    shapes.retain(|id| objects.contains(*id));
    let action = Action::Reorder {
        parent_id: id,
        shapes,
        allow_altering_copies: false,
    };
    apply(objects, &action)?;
    Ok(objects.get(id).is_some_and(|grid| grid.children() != before))
}
