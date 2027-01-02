// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A component that is made again from another one of the same file: `duplicate-component` of `app.common.logic.libraries`.

use std::sync::Arc;

use rustc_hash::FxHashMap;

use super::clone::remap_cells;
use crate::cljs::{Uuid, kw, next_id};
use crate::component::{component_of, has_layout, is_main};
use crate::geom::move_shape;
use crate::model::Objects;
use crate::model::tree::with_parents;
use crate::refused::{Refused, Result};
use crate::value::{Point, Shape, Value};

/// How far from the first one the new one goes.
const AWAY: f64 = 50.0;

/// The ids of what is new.
#[derive(Clone, Copy, Debug)]
pub struct New {
    pub component: Uuid,
    pub main: Uuid,
}

struct Copier<'a> {
    objects: &'a Objects,
    component: Uuid,
    new: New,
    by: Point,
    layers: Vec<(Uuid, Shape)>,
}

/// The layers of the new main, each one before the ones inside of it.
pub fn duplicate_main(objects: &Objects, main: Uuid, new: New) -> Result<Vec<Arc<Shape>>> {
    let shape = objects.get(main).ok_or_else(|| Refused::new("the main of a component is not there"))?;
    let component = component_of(shape).ok_or_else(|| Refused::new("a main has no component"))?;
    let parent = shape.parent_id().unwrap_or(Uuid::ZERO);
    let frame = match objects.get(parent) {
        Some(parent) if parent.kind() == Some(kw::FRAME) => parent.id(),
        parent => parent.and_then(|parent| parent.frame_id()).unwrap_or(Uuid::ZERO),
    };
    let width = shape.get(kw::WIDTH).as_number().unwrap_or(0.0);
    let by = Point { x: width + AWAY, y: 0.0 };
    let mut copier = Copier {
        objects,
        component,
        new,
        by,
        layers: Vec::new(),
    };
    copier.copy(shape, new.main, parent, frame)?;
    let ids: FxHashMap<Uuid, Uuid> = copier.layers.iter().map(|(old, shape)| (*old, shape.id())).collect();
    let nested = |shape: &Shape| is_main(shape) && component_of(shape) != Some(component);
    let layers = copier.layers.into_iter().map(|(old, mut shape)| {
        if let Some(frame) = shape.frame_id().and_then(|frame| ids.get(&frame)) {
            shape.set(kw::FRAME_ID, *frame);
        }
        let inside = |shape: &Arc<Shape>| ids.contains_key(&shape.id()) && nested(shape);
        if objects.get(old).is_some_and(inside) {
            shape.remove(kw::MAIN_INSTANCE);
        }
        if with_parents(objects, old).any(inside) {
            shape.set(kw::SHAPE_REF, old);
        }
        Arc::new(shape)
    });
    Ok(layers.collect())
}

impl Copier<'_> {
    /// `clone-shape`
    fn copy(&mut self, old: &Arc<Shape>, id: Uuid, parent: Uuid, frame: Uuid) -> Result<()> {
        let place = self.layers.len();
        self.layers.push((old.id(), old.as_ref().clone()));
        let inside = if old.kind() == Some(kw::FRAME) { id } else { frame };
        let mut children = Vec::new();
        for child in old.children() {
            let child = self
                .objects
                .get(*child)
                .ok_or_else(|| Refused::new("a layer that is copied has a child that is not in the page"))?;
            let new = next_id();
            self.copy(child, new, id, inside)?;
            children.push(Value::Uuid(new));
        }
        let mut shape = old.as_ref().clone();
        shape.set(kw::ID, id);
        shape.set(kw::PARENT_ID, parent);
        shape.set(kw::FRAME_ID, frame);
        if !shape.get(kw::SHAPES).is_nil() {
            shape.set(kw::SHAPES, Value::vector(children));
        }
        if has_layout(&shape, kw::GRID) {
            let layers = self.layers[place + 1..].iter().map(|(old, shape)| (*old, shape.id()));
            let cells = remap_cells(&shape.get(kw::LAYOUT_GRID_CELLS), &layers.collect::<Vec<_>>());
            shape.set(kw::LAYOUT_GRID_CELLS, cells);
        }
        if component_of(&shape) == Some(self.component) {
            shape.set(kw::COMPONENT_ID, self.new.component);
        }
        move_shape(&mut shape, self.by)?;
        self.layers[place].1 = shape;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_new_main_has_its_own_ids() {
        let [component, board, inside] = [1, 2, 3].map(Uuid::numbered);
        let mut child = Shape::default();
        child.set(kw::ID, inside);
        child.set(kw::TYPE, kw::FRAME);
        child.set(kw::PARENT_ID, board);
        child.set(kw::FRAME_ID, board);
        let mut main = Shape::default();
        main.set(kw::ID, board);
        main.set(kw::TYPE, kw::FRAME);
        main.set(kw::WIDTH, 100.0);
        main.set(kw::COMPONENT_ID, component);
        main.set(kw::SHAPES, Value::vector(vec![inside.into()]));
        let mut objects = Objects::default();
        objects.set(board, main);
        objects.set(inside, child);
        let new = New {
            component: Uuid::numbered(8),
            main: Uuid::numbered(9),
        };
        let layers = duplicate_main(&objects, board, new).unwrap();
        assert_eq!(layers[0].id(), new.main);
        assert_eq!(component_of(&layers[0]), Some(new.component));
        assert_eq!(layers[0].children(), [layers[1].id()]);
        assert_eq!(layers[1].parent_id(), Some(new.main));
        assert_eq!(layers[1].frame_id(), Some(new.main));
        assert_ne!(layers[1].id(), inside);
    }
}
