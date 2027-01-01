// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Adds, deletes and moves the layers of a copy as in its main: `add-shape-to-instance`, `remove-shape` and `move-shape`.

use std::sync::Arc;

use super::builder::Changes;
use super::clone::{Copied, clone_layers};
use crate::cljs::kw;
use crate::component::{is_main_of, touched_group};
use crate::model::tree::{children_ids, parent_ids, position_on_parent, with_children_ids};
use crate::model::{Action, Container, Objects};
use crate::refused::{Refused, Result};
use crate::value::Shape;

/// The heads of the two components that are compared.
#[derive(Clone, Copy)]
pub struct Roots<'a> {
    pub copy: &'a Shape,
    pub main: &'a Shape,
}

pub fn add(changes: &mut Changes, container: &Container, main: &Arc<Shape>, mains: &Objects, index: usize, roots: Roots<'_>) -> Result<()> {
    let objects = &container.objects;
    let parent_of_main = main.parent_id().and_then(|id| mains.get(id));
    let is_parent = |shape: &&Arc<Shape>| parent_of_main.is_some_and(|main| is_main_of(main, shape));
    let inside = with_children_ids(objects, roots.copy.id());
    let parent = inside.iter().filter_map(|id| objects.get(*id)).find(is_parent);
    let parent = parent.ok_or_else(|| Refused::new("a layer is added to a main, and its copy does not have the parent of it"))?;
    if touched_group(parent, kw::SHAPES_GROUP) {
        return Ok(());
    }
    let mut parents = vec![parent.id()];
    parents.extend(parent_ids(objects, parent.id()));
    let added = clone_layers(&Copied { main, mains, parent, roots })?;
    for shape in &added {
        changes.redo(Action::Add {
            id: shape.id(),
            parent_id: shape.parent_id(),
            frame_id: shape.frame_id(),
            index: Some(index),
            ignore_touched: true,
            shape: shape.clone(),
        });
    }
    changes.redo(Action::Register { shapes: parents.clone() });
    changes.undo(Action::Register { shapes: parents });
    for shape in &added {
        changes.undo(Action::Delete {
            id: shape.id(),
            ignore_touched: true,
        });
    }
    changes.apply()
}

/// Everything inside goes too, from the bottom.
pub fn remove(changes: &mut Changes, container: &Container, shape: &Shape) -> Result<()> {
    let objects = &container.objects;
    let parents = parent_ids(objects, shape.id());
    if parents
        .first()
        .and_then(|id| objects.get(*id))
        .is_some_and(|parent| touched_group(parent, kw::SHAPES_GROUP))
    {
        return Ok(());
    }
    let mut ids = vec![shape.id()];
    ids.extend(children_ids(objects, shape.id()));
    ids.reverse();
    for id in &ids {
        changes.redo(Action::Delete {
            id: *id,
            ignore_touched: true,
        });
    }
    changes.redo(Action::Register { shapes: parents.clone() });
    changes.undo(Action::Register { shapes: parents });
    for id in ids {
        let Some(shape) = objects.get(id) else { continue };
        changes.undo(Action::Add {
            id,
            parent_id: shape.parent_id(),
            frame_id: shape.frame_id(),
            index: position_on_parent(objects, id),
            ignore_touched: true,
            shape: shape.clone(),
        });
    }
    changes.apply()
}

pub fn move_in_parent(changes: &mut Changes, container: &Container, shape: &Shape, before: usize, after: usize) -> Result<()> {
    let Some(parent_id) = shape.parent_id() else { return Ok(()) };
    let parent = container.objects.get(parent_id);
    if parent.is_some_and(|parent| touched_group(parent, kw::SHAPES_GROUP)) {
        return Ok(());
    }
    let to = |index| Action::Move {
        parent_id,
        shapes: vec![shape.id()],
        index: Some(index),
        ignore_touched: true,
        allow_altering_copies: true,
    };
    changes.redo(to(after));
    changes.undo(to(before));
    changes.apply()
}
