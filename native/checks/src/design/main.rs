// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A layer that another one follows.

use std::sync::Arc;

use penpot_sync_engine::model::Objects;
use penpot_sync_engine::value::Shape;

/// A layer of a component, with the ones around it: what ClojureScript has in its meta.
#[derive(Clone)]
pub struct Main<'a> {
    pub shape: Arc<Shape>,
    pub objects: &'a Objects,
}

impl<'a> Main<'a> {
    /// The frame, or whatever it is, around it.
    pub fn parent(&self) -> Option<&'a Arc<Shape>> {
        self.objects.get(self.shape.parent_id()?)
    }
}

/// A layer and the ones of its page.
#[derive(Clone, Copy)]
pub struct Place<'a> {
    pub objects: &'a Objects,
    pub shape: &'a Arc<Shape>,
}

impl<'a> Place<'a> {
    pub fn parent(&self) -> Option<&'a Arc<Shape>> {
        self.objects.get(self.shape.parent_id()?)
    }
}
