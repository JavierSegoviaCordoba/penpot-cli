// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The layer that another one follows. From `app.common.types.file` and seen.cljs.

use penpot_sync_engine::cljs::{Keyword, kw};
use penpot_sync_engine::component::{parent_heads, touched_group};
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::value::Shape;

use super::{Design, Main};
use crate::plain::{HEIGHT, WIDTH, frame_side, swap_slot, token};

/// How many mains above the gap of a copy is looked for.
const MOST_MAINS: usize = 12;

impl<'a> Design<'a> {
    /// `find-ref-shape`, also in the deleted components: the layer in the first component above that has it.
    pub fn ref_of(&self, objects: &Objects, shape: &Shape) -> Option<Main<'a>> {
        self.find_ref(objects, shape, true)
    }

    pub(super) fn find_ref(&self, objects: &Objects, shape: &Shape, include_deleted: bool) -> Option<Main<'a>> {
        let id = shape.shape_ref()?;
        parent_heads(objects, shape)
            .into_iter()
            .find_map(|head| self.layer_of(self.component(head, include_deleted)?, id))
    }

    /// The layer of the main that this one follows; for a swapped piece, the one that had its place.
    pub fn near_main(&self, objects: &Objects, shape: &Shape) -> Option<Main<'a>> {
        if swap_slot(shape).is_none() {
            return self.ref_of(objects, shape);
        }
        let parent = objects.get(shape.parent_id()?)?;
        self.room(objects, shape, &self.ref_of(objects, parent)?)
    }

    /// The layer that gives its gap to a copy: up the mains until one that has its own. Nil when it is the copy itself.
    pub fn gap_source(&self, objects: &Objects, shape: &Shape) -> Option<Main<'a>> {
        let own = Keyword::new("layout-gap");
        if shape.shape_ref().is_none() || touched_group(shape, own) {
            return None;
        }
        let mut main = self.ref_of(objects, shape)?;
        for _ in 0..MOST_MAINS {
            if main.shape.shape_ref().is_none() || touched_group(&main.shape, own) {
                break;
            }
            let Some(next) = self.ref_of(main.objects, &main.shape) else { break };
            main = next;
        }
        Some(main)
    }

    /// The sides of a copy whose size is not the one of its component: the place gave them.
    pub fn given_axes(&self, shape: &Shape) -> Vec<Keyword> {
        let Some(root) = self.component_of(shape).and_then(|used| self.root_of(used)) else {
            return Vec::new();
        };
        let given = |axis: &Keyword| {
            (frame_side(Some(shape), *axis) - frame_side(Some(root), *axis)).abs() > 0.4 || token(shape, *axis) != token(root, *axis)
        };
        [WIDTH, HEIGHT].into_iter().filter(given).collect()
    }

    /// The name of the component of a layer. Nil when it has none.
    pub fn component_name(&self, shape: &Shape) -> Option<String> {
        Some(self.component_of(shape)?.written().get(kw::NAME).as_text()?.to_owned())
    }
}
