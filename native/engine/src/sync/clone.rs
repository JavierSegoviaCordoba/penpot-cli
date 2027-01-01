// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! New copies of a layer of a main and of everything inside: `clone-shape` of `app.common.types.shape-tree`.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use super::layers::Roots;
use super::place::reposition;
use crate::cljs::{Uuid, kw};
use crate::component::has_layout;
use crate::model::Objects;
use crate::refused::{Refused, Result};
use crate::value::{Map, Shape, Value};

pub struct Copied<'a> {
    pub main: &'a Arc<Shape>,
    pub mains: &'a Objects,
    /// Where it goes.
    pub parent: &'a Shape,
    pub roots: Roots<'a>,
}

static LAST: AtomicU64 = AtomicU64::new(0);

fn next_id() -> Uuid {
    Uuid::numbered(LAST.fetch_add(1, Ordering::Relaxed) + 1)
}

/// Each layer before the ones inside of it.
pub fn clone_layers(copied: &Copied<'_>) -> Result<Vec<Arc<Shape>>> {
    let parent = copied.parent;
    let frame = if parent.kind() == Some(kw::FRAME) {
        Some(parent.id())
    } else {
        parent.frame_id()
    };
    let mut layers = Vec::new();
    clone_layer(copied, copied.main, parent.id(), frame, &mut layers)?;
    Ok(layers.into_iter().map(|(_, layer)| layer).collect())
}

/// Each new layer goes with the id of its main.
type Layers = Vec<(Uuid, Arc<Shape>)>;

fn clone_layer(copied: &Copied<'_>, main: &Arc<Shape>, parent: Uuid, frame: Option<Uuid>, layers: &mut Layers) -> Result<Uuid> {
    let id = next_id();
    let place = layers.len();
    layers.push((main.id(), main.clone()));
    let frame_inside = if main.kind() == Some(kw::FRAME) { Some(id) } else { frame };
    let mut children = Vec::new();
    for child in main.children() {
        let child = copied
            .mains
            .get(*child)
            .ok_or_else(|| Refused::new("a layer that is added has a child that is not in the page"))?;
        children.push(Value::Uuid(clone_layer(copied, child, id, frame_inside, layers)?));
    }
    let mut shape = main.as_ref().clone();
    shape.set(kw::ID, id);
    shape.set(kw::PARENT_ID, parent);
    shape.set(kw::FRAME_ID, frame.unwrap_or(Uuid::ZERO));
    if !shape.get(kw::SHAPES).is_nil() {
        shape.set(kw::SHAPES, Value::vector(children));
    }
    if has_layout(&shape, kw::GRID) {
        let cells = remap_cells(&shape.get(kw::LAYOUT_GRID_CELLS), &layers[place + 1..]);
        shape.set(kw::LAYOUT_GRID_CELLS, cells);
    }
    let mut shape = reposition(&shape, copied.roots.main, copied.roots.copy)?;
    if Arc::ptr_eq(main, copied.main) {
        shape.set(kw::FRAME_ID, frame);
    }
    shape.set(kw::SHAPE_REF, main.id());
    shape.remove(kw::TOUCHED);
    layers[place].1 = Arc::new(shape);
    Ok(id)
}

/// `remap-grid-cells`: the cells have the new layers.
fn remap_cells(cells: &Value, layers: &[(Uuid, Arc<Shape>)]) -> Value {
    let new = |id: &Value| {
        let found = layers.iter().find(|(main, _)| id.as_uuid() == Some(*main));
        found.map_or_else(|| id.clone(), |(_, layer)| layer.id().into())
    };
    let cells = cells.as_map().into_iter().flat_map(Map::iter).map(|(id, cell)| {
        let mut cell = cell.clone();
        if let Value::Map(cell) = &mut cell {
            let shapes = cell.get(kw::SHAPES).items().unwrap_or_default();
            let shapes = shapes.iter().filter(|id| !id.is_nil()).map(new).collect();
            Arc::make_mut(cell).set(kw::SHAPES, Value::vector(shapes));
        }
        (id.clone(), cell)
    });
    Value::Map(Arc::new(cells.collect()))
}
