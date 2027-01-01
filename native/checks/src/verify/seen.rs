// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A page that is looked at, and the layers of the components that the ones of it follow, each one looked for only once.

use std::cell::RefCell;

use penpot_sync_engine::cljs::Uuid;
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::value::{Shape, Value};
use rustc_hash::FxHashMap;

use super::Look;
use crate::design::{Main, Page};
use crate::plain::swap_slot;

pub struct Seen<'a> {
    pub look: Look<'a>,
    pub objects: &'a Objects,
    pub page: Value,
    followed: RefCell<FxHashMap<Uuid, Option<Main<'a>>>>,
}

impl<'a> Seen<'a> {
    pub fn new(look: Look<'a>, page: &Page<'a>) -> Self {
        Self {
            look,
            objects: page.objects,
            page: page.name.clone(),
            followed: RefCell::default(),
        }
    }

    /// The layer that one of the page follows.
    pub fn ref_of(&self, id: Uuid) -> Option<Main<'a>> {
        let known = self.followed.borrow().get(&id).cloned();
        known.unwrap_or_else(|| {
            let found = self.objects.get(id).and_then(|shape| self.look.design.ref_of(self.objects, shape));
            self.followed.borrow_mut().insert(id, found.clone());
            found
        })
    }

    /// The layer in whose place a swapped piece is.
    pub fn room(&self, shape: &Shape) -> Option<Main<'a>> {
        self.look.design.room(self.objects, shape, &self.ref_of(shape.parent_id()?)?)
    }

    /// The layer whose place a layer of a copy has.
    pub fn near_main(&self, shape: &Shape) -> Option<Main<'a>> {
        if swap_slot(shape).is_some() {
            self.room(shape)
        } else {
            self.ref_of(shape.id())
        }
    }
}
