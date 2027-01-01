// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The place of a piece that was swapped for another component.

use std::sync::Arc;

use penpot_sync_engine::cljs::Uuid;
use penpot_sync_engine::component::head_shape;
use penpot_sync_engine::model::{Objects, tree};
use penpot_sync_engine::value::Shape;

use super::{Design, Main};
use crate::plain::swap_slot;

/// Above it the components are one inside of the other without an end, and there is no answer.
const MOST_COMPONENTS: usize = 200;

impl<'a> Design<'a> {
    /// The layer of the main in whose place a swapped piece is. `main`: the one of its parent.
    pub fn room(&self, objects: &Objects, shape: &Shape, main: &Main<'a>) -> Option<Main<'a>> {
        let slot = swap_slot(shape)?;
        let kids: Vec<&Arc<Shape>> = main.shape.children().iter().filter_map(|id| main.objects.get(*id)).collect();
        let find = |is: &dyn Fn(&Shape) -> bool| kids.iter().copied().find(|kid| is(kid));
        let found = find(&|kid| kid.id() == slot || swap_slot(kid) == Some(slot))
            .or_else(|| find(&|kid| kid.shape_ref() == Some(slot)))
            .or_else(|| {
                let id = self.ref_before_swap(objects, shape, slot);
                find(&|kid| Some(kid.id()) == id)
                    .or_else(|| main.objects.get(id?))
                    .or_else(|| main.objects.get(slot))
            });
        Some(Main {
            shape: found?.clone(),
            objects: main.objects,
        })
    }

    /// `find-ref-id-for-swapped`.
    fn ref_before_swap(&self, objects: &Objects, shape: &Shape, slot: Uuid) -> Option<Uuid> {
        let head = head_shape(objects, objects.get(shape.parent_id()?)?)?;
        let main = self.find_ref(objects, head, false)?;
        self.next_related(&main.shape, slot, MOST_COMPONENTS)
    }

    /// `find-next-related-swap-shape-id`: up the chain of mains until the one that has the piece of the slot.
    fn next_related(&self, parent: &Shape, slot: Uuid, left: usize) -> Option<Uuid> {
        let objects = self.component_of(parent).and_then(|used| self.layers_of(used))?;
        let children = tree::children_ids(objects, parent.id());
        if children.contains(&slot) && objects.contains(slot) {
            return Some(slot);
        }
        let above = if left == 0 { None } else { self.find_ref(objects, parent, false) };
        let next = above.and_then(|main| self.next_related(&main.shape, slot, left - 1));
        // Without one above, Penpot takes the first child that follows nothing.
        let found = children
            .iter()
            .map(|id| objects.get(*id))
            .find(|child| child.and_then(|child| child.shape_ref()) == next);
        Some(found??.id())
    }
}
