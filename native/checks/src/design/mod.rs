// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The file that is looked at with everything that it uses, and where each layer of a copy comes from.

mod component;
mod main;
mod mains;
mod swapped;

use std::sync::Arc;

use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::model::{ContainerId, File, Files, Objects};
use penpot_sync_engine::refused::{Refused, Result};
use penpot_sync_engine::value::Value;
use rustc_hash::FxHashMap;

pub use component::Used;
pub use main::{Main, Place};

/// A file, its libraries, and the pages of it that are not as they were read.
#[derive(Clone)]
pub struct Design<'a> {
    files: &'a Files,
    file: &'a File,
    changed: Vec<(Uuid, &'a Objects)>,
    /// The layers of each deleted component, by file and component.
    deleted: Arc<FxHashMap<(Uuid, Uuid), &'a Objects>>,
}

/// A page of the file.
#[derive(Clone)]
pub struct Page<'a> {
    pub id: Uuid,
    pub name: Value,
    pub objects: &'a Objects,
}

impl<'a> Design<'a> {
    /// `files` has the file that is looked at too.
    pub fn new(files: &'a Files, file: Uuid) -> Result<Self> {
        let file = files.get(&file).ok_or_else(|| Refused::new("the file is not there"))?;
        let mut deleted = FxHashMap::default();
        for file in files.values() {
            for container in file.containers() {
                if let ContainerId::Component(id) = container.id {
                    deleted.insert((file.id, id), &container.objects);
                }
            }
        }
        Ok(Self {
            files,
            file,
            changed: Vec::new(),
            deleted: deleted.into(),
        })
    }

    /// The same with other layers in a page of the file.
    pub fn with_page(&self, page: Uuid, objects: &'a Objects) -> Self {
        let mut design = self.clone();
        design.changed.retain(|(id, _)| *id != page);
        design.changed.push((page, objects));
        design
    }

    pub fn id(&self) -> Uuid {
        self.file.id
    }

    pub fn file(&self, id: Uuid) -> Option<&'a File> {
        self.files.get(&id).map(Arc::as_ref)
    }

    /// The pages of the file, as they are walked.
    pub fn pages(&self) -> Vec<Page<'a>> {
        let index = self.file.data(kw::PAGES_INDEX);
        let pages = self.file.containers().filter_map(|container| {
            let ContainerId::Page(id) = container.id else { return None };
            let name = index.as_map()?.get(id).get(kw::NAME);
            let objects = self.page(self.file.id, id)?;
            Some(Page { id, name, objects })
        });
        pages.collect()
    }

    /// The layers of a page of any file.
    pub fn page(&self, file: Uuid, page: Uuid) -> Option<&'a Objects> {
        if file == self.file.id
            && let Some((_, objects)) = self.changed.iter().find(|(id, _)| *id == page)
        {
            return Some(objects);
        }
        Some(&self.file(file)?.page(page)?.objects)
    }

    /// A layer with this id in any page of any file, this file first.
    pub fn anywhere(&self, id: Uuid) -> Option<Main<'a>> {
        let others = self.files.values().map(Arc::as_ref).filter(|file| file.id != self.file.id);
        std::iter::once(self.file).chain(others).find_map(|file| {
            file.containers().find_map(|container| {
                let ContainerId::Page(page) = container.id else { return None };
                let objects = self.page(file.id, page)?;
                let shape = objects.get(id)?.clone();
                Some(Main { shape, objects })
            })
        })
    }
}
