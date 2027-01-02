// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A new copy of a component: `make-component-instance` of `app.common.types.container`, at the corner of a page.

use std::sync::Arc;

use super::clone::remap_cells;
use crate::cljs::{Keyword, Uuid, kw, next_id};
use crate::component::{has_any_layout, has_layout};
use crate::geom::move_shape;
use crate::model::{File, Objects};
use crate::refused::{Refused, Result};
use crate::value::{Point, Shape, Value};

/// `swap-keep-attrs`: what is of the place of the main and not of the component.
pub(crate) const OF_ITS_PLACE: [&str; 12] = [
    "layout-item-margin",
    "layout-item-margin-type",
    "layout-item-h-sizing",
    "layout-item-v-sizing",
    "layout-item-max-h",
    "layout-item-min-h",
    "layout-item-max-w",
    "layout-item-min-w",
    "layout-item-absolute",
    "layout-item-z-index",
    "layout-item-align-self",
    "interactions",
];

struct Copier<'a> {
    mains: &'a Objects,
    main: Uuid,
    by: Point,
    layers: Vec<(Uuid, Shape)>,
}

/// A new copy in the corner of the page.
pub fn new_copy(library: &File, component: Uuid) -> Result<Vec<Arc<Shape>>> {
    new_copy_at(library, component, next_id(), Point { x: 0.0, y: 0.0 })
}

/// The layers of the new copy, each one before the ones inside of it. The first one is its head, with the id `head`.
pub fn new_copy_at(library: &File, component: Uuid, head: Uuid, at: Point) -> Result<Vec<Arc<Shape>>> {
    let missing = || Refused::new("a component has no main");
    let known = library.component(component, false).ok_or_else(missing)?;
    let mains = &library.container_of(known).ok_or_else(missing)?.objects;
    let main = known.main_id.and_then(|id| mains.get(id)).ok_or_else(missing)?;
    let number = |key| main.get(key).as_number();
    let corner = number(kw::X).zip(number(kw::Y));
    let (x, y) = corner.ok_or_else(|| Refused::new("the main of a component has no place"))?;
    let mut copier = Copier {
        mains,
        main: main.id(),
        by: Point { x: at.x - x, y: at.y - y },
        layers: Vec::new(),
    };
    copier.copy(main, head, Uuid::ZERO, Uuid::ZERO)?;
    let mut layers = copier.layers.into_iter().map(|(_, layer)| layer).collect::<Vec<_>>();
    if let Some(head) = layers.first_mut() {
        head.set(kw::COMPONENT_ID, component);
        head.set(kw::COMPONENT_FILE, library.id);
        head.set(kw::COMPONENT_ROOT, true);
    }
    Ok(layers.into_iter().map(Arc::new).collect())
}

/// `remove-swap-keep-attrs`
fn without_place(main: &Shape) -> Shape {
    let sides = [kw::LAYOUT_ITEM_H_SIZING, kw::LAYOUT_ITEM_V_SIZING];
    let hugs = |side: &Keyword| has_any_layout(main) && main.get(*side).as_keyword().is_some_and(|sizing| sizing.name() == "auto");
    let mut shape = main.clone();
    for name in OF_ITS_PLACE {
        shape.remove(Keyword::new(name));
    }
    for side in sides.into_iter().filter(hugs) {
        shape.set(side, Keyword::new("auto"));
    }
    shape
}

impl Copier<'_> {
    /// `clone-shape`
    fn copy(&mut self, old: &Arc<Shape>, id: Uuid, parent: Uuid, frame: Uuid) -> Result<()> {
        let mut shape = if old.id() == self.main {
            without_place(old)
        } else {
            old.as_ref().clone()
        };
        let place = self.layers.len();
        self.layers.push((old.id(), Shape::default()));
        let inside = if old.kind() == Some(kw::FRAME) { id } else { frame };
        let mut children = Vec::new();
        for child in old.children() {
            let child = self.mains.get(*child);
            let child = child.ok_or_else(|| Refused::new("the main of a component has a child that is not in its page"))?;
            let new = next_id();
            self.copy(child, new, id, inside)?;
            children.push(Value::Uuid(new));
        }
        shape.set(kw::ID, id);
        shape.set(kw::PARENT_ID, parent);
        shape.set(kw::FRAME_ID, frame);
        if !shape.get(kw::SHAPES).is_nil() {
            shape.set(kw::SHAPES, Value::vector(children));
        }
        if has_layout(&shape, kw::GRID) {
            let new = self.layers[place + 1..].iter().map(|(old, shape)| (*old, shape.id()));
            let cells = remap_cells(&shape.get(kw::LAYOUT_GRID_CELLS), &new.collect::<Vec<_>>());
            shape.set(kw::LAYOUT_GRID_CELLS, cells);
        }
        move_shape(&mut shape, self.by)?;
        for attribute in [kw::TOUCHED, kw::MAIN_INSTANCE, kw::COMPONENT_ROOT] {
            shape.remove(attribute);
        }
        shape.remove(Keyword::new("variant-id"));
        shape.remove(Keyword::new("variant-name"));
        shape.set(kw::SHAPE_REF, old.id());
        self.layers[place].1 = shape;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_place_of_the_main_does_not_go_with_the_copy() {
        let mut main = Shape::default();
        main.set(kw::TYPE, kw::FRAME);
        main.set(Keyword::new("layout"), Keyword::new("flex"));
        main.set(kw::LAYOUT_ITEM_H_SIZING, Keyword::new("auto"));
        main.set(kw::LAYOUT_ITEM_V_SIZING, Keyword::new("fill"));
        main.set(Keyword::new("layout-item-absolute"), true);
        let copy = without_place(&main);
        assert_eq!(copy.get(kw::LAYOUT_ITEM_H_SIZING), Keyword::new("auto").into());
        assert!(copy.get(kw::LAYOUT_ITEM_V_SIZING).is_nil());
        assert!(copy.get(Keyword::new("layout-item-absolute")).is_nil());
    }
}
