// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Applies a change to the layers of a container, as `process-change` of `app.common.files.changes` does.

mod attribute;
pub mod boolean;
mod grids;
mod groups;
mod moving;
mod parents;
mod places;
mod token_groups;

pub use attribute::close;
pub use grids::{order_grid, settle_grids, writes_order};
pub use parents::resize_parents;

use crate::model::{Action, Objects, Operation};
use crate::refused::Result;

/// Says if it touched a layer, which is what makes its component a modified one.
pub fn apply(objects: &mut Objects, action: &Action) -> Result<bool> {
    match action {
        Action::Modify { id, operations } => {
            let Some(shape) = objects.get(*id) else { return Ok(false) };
            let mut shape = shape.as_ref().clone();
            let mut touched = false;
            for operation in operations {
                match operation {
                    Operation::Set {
                        attribute: key,
                        value,
                        ignore_touched,
                        ignore_geometry,
                    } => touched = attribute::set(&mut shape, *key, value, ignore_touched == &Some(true), ignore_geometry == &Some(true))?,
                    Operation::SetTouched(groups) => attribute::set_touched(&mut shape, groups),
                }
            }
            objects.set(*id, shape);
            return Ok(touched);
        }
        Action::Add {
            id,
            parent_id,
            frame_id,
            index,
            ignore_touched,
            shape,
        } => places::add(objects, *id, shape, *frame_id, parent_id.or(*frame_id), *index, *ignore_touched),
        Action::Delete { id, ignore_touched } => places::delete(objects, *id, *ignore_touched),
        Action::Move {
            parent_id,
            shapes,
            index,
            allow_altering_copies,
            ..
        } => moving::move_to(objects, *parent_id, shapes, *index, *allow_altering_copies),
        Action::Reorder {
            parent_id,
            shapes,
            allow_altering_copies,
        } => moving::reorder(objects, *parent_id, shapes, *allow_altering_copies),
        Action::Register { shapes } => groups::measure(objects, shapes)?,
    }
    Ok(false)
}
