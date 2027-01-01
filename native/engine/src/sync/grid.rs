// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The cells of a grid in a copy: `update-grid-copy-attrs`.

use rustc_hash::FxHashMap;

use super::builder::Changes;
use super::find::ref_shape;
use crate::cljs::{Uuid, kw};
use crate::component::swap_slot;
use crate::grid::{Cells, assign, merge, remap};
use crate::model::{Component, File};
use crate::refused::Result;
use crate::value::Shape;

pub fn update_cells(changes: &mut Changes, copy: &Shape, main: &Shape, file: &File, component: &Component) -> Result<()> {
    changes.apply()?;
    let objects = changes.container().objects;
    // The pieces of the main that were swapped, by the place where they are.
    let page = component.main_page.and_then(|page| file.page(page));
    let mut swapped: FxHashMap<Uuid, Uuid> = FxHashMap::default();
    for child in main.children().iter().filter_map(|id| page?.objects.get(*id)) {
        if let Some(slot) = swap_slot(child) {
            swapped.entry(slot).or_insert(child.id());
        }
    }
    changes.update(&[copy.id()], true, |copy| {
        let of_main = |shape: &Shape| match swap_slot(shape) {
            Some(slot) => swapped.get(&slot).copied(),
            None => ref_shape(file, component, shape).map(|main| main.shape.id()),
        };
        let children = copy.children().iter().filter_map(|id| objects.get(*id));
        let ids = children.filter_map(|child| Some((of_main(child)?, child.id()))).collect();
        let (mut mine, mut theirs) = (Cells::of(copy)?, Cells::of(main)?);
        mine.keep_shapes(|shape| shape.as_uuid().is_some_and(|id| copy.children().contains(&id)));
        remap(&mut theirs, &ids);
        copy.set(kw::LAYOUT_GRID_CELLS, merge(&theirs, mine).into_value());
        assign(copy, &objects)
    })
}
