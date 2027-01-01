// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The component of a layer.

use std::sync::Arc;

use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::component::{component_of, file_of};
use penpot_sync_engine::model::{Component, File, Objects, tree};
use penpot_sync_engine::value::{Shape, Value};

use super::{Design, Main};

/// A component of a file.
#[derive(Clone, Copy)]
pub struct Used<'a> {
    pub file: &'a File,
    pub component: &'a Component,
}

impl Used<'_> {
    /// As it is written in its file: its name, its annotation.
    pub fn written(&self) -> Value {
        let all = self.file.data(kw::COMPONENTS);
        all.as_map().map_or(Value::Nil, |all| all.get(self.component.id).clone())
    }

    pub fn name(&self) -> Value {
        self.written().get(kw::NAME)
    }
}

impl<'a> Design<'a> {
    /// The component of a copy or of a main, also a deleted one.
    pub fn component_of(&self, shape: &Shape) -> Option<Used<'a>> {
        self.component(shape, true)
    }

    pub(super) fn component(&self, shape: &Shape, include_deleted: bool) -> Option<Used<'a>> {
        let id = component_of(shape)?;
        let file = self.file(file_of(shape)?)?;
        let component = file.component(id, include_deleted)?;
        Some(Used { file, component })
    }

    /// `get-component-page`: the page where its main is, or was.
    pub fn page_of(&self, used: Used<'a>) -> Option<&'a Objects> {
        self.page(used.file.id, used.component.main_page?)
    }

    fn deleted(&self, used: Used<'a>) -> Option<&'a Objects> {
        self.deleted.get(&(used.file.id, used.component.id)).copied()
    }

    /// `get-component-container`.
    pub(super) fn layers_of(&self, used: Used<'a>) -> Option<&'a Objects> {
        if used.component.deleted {
            self.deleted(used)
        } else {
            self.page_of(used)
        }
    }

    /// `get-component-root`.
    pub fn root_of(&self, used: Used<'a>) -> Option<&'a Arc<Shape>> {
        let main = used.component.main_id;
        if used.component.deleted {
            self.deleted(used)?.get(main.unwrap_or(used.component.id))
        } else {
            self.page_of(used)?.get(main?)
        }
    }

    /// `get-component-shape`: a layer of a component by its id.
    pub(super) fn layer_of(&self, used: Used<'a>, id: Uuid) -> Option<Main<'a>> {
        let objects = self.layers_of(used)?;
        let shape = if used.component.deleted {
            objects.get(id)
        } else {
            tree::child(objects, used.component.main_id?, id)
        };
        Some(Main {
            shape: shape?.clone(),
            objects,
        })
    }
}
