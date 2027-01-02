// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The files that a job needs, and only the ones that the next file uses stay open.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Result;
use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::model::{File, Files};
use penpot_sync_engine::value::Value;
use rustc_hash::{FxHashMap, FxHashSet};

use crate::files::{Downloads, read};
use crate::server::Failed;

pub struct Shelf<'a> {
    downloads: Downloads<'a>,
    /// Where each one is on the disk: as it would be, or as it was given.
    paths: FxHashMap<Uuid, PathBuf>,
    open: Files,
    /// The ones that are not there any more.
    lost: FxHashSet<Uuid>,
}

/// The files that the copies of a file come from.
fn used(file: &File) -> FxHashSet<Uuid> {
    let mut used = FxHashSet::default();
    for page in file.containers() {
        let layers = page.objects.ids().filter_map(|id| page.objects.get(id));
        used.extend(layers.filter_map(|layer| layer.get(kw::COMPONENT_FILE).as_uuid()));
    }
    used.remove(&file.id);
    used
}

/// Only what is not there any more is left out. A server that does not answer is said, never taken for nothing.
fn is_not_there(error: &anyhow::Error) -> bool {
    let status = error.downcast_ref::<Failed>().and_then(|failed| failed.status);
    matches!(status, Some(403 | 404))
}

impl<'a> Shelf<'a> {
    pub fn new(downloads: Downloads<'a>, libraries: &BTreeMap<String, PathBuf>) -> Result<Self> {
        let paths = libraries.iter().map(|(id, path)| Ok((super::job::id(id)?, path.clone())));
        Ok(Self {
            downloads,
            paths: paths.collect::<Result<_>>()?,
            open: Files::default(),
            lost: FxHashSet::default(),
        })
    }

    /// From now on the file is as it is there.
    pub fn put(&mut self, id: Uuid, path: PathBuf) {
        self.open.remove(&id);
        self.paths.insert(id, path);
    }

    pub fn download(&self, id: Uuid) -> Result<Value> {
        self.downloads.file(id)
    }

    fn file(&mut self, id: Uuid) -> Result<Option<Arc<File>>> {
        if let Some(file) = self.open.get(&id) {
            return Ok(Some(file.clone()));
        }
        if self.lost.contains(&id) {
            return Ok(None);
        }
        let value = match self.paths.get(&id) {
            Some(path) => read(path)?,
            None => match self.downloads.file(id) {
                Err(error) if is_not_there(&error) => {
                    self.lost.insert(id);
                    return Ok(None);
                }
                file => file?,
            },
        };
        Ok(Some(Arc::new(File::new(value)?)))
    }

    /// The libraries of some files and the ones that these use. The others are let go.
    pub fn libraries(&mut self, of: &[&File]) -> Result<Files> {
        let own = of.first().map(|file| file.id);
        let mut all = Files::default();
        let mut todo: Vec<Uuid> = of.iter().flat_map(|file| used(file)).collect();
        while let Some(id) = todo.pop() {
            if Some(id) == own || all.contains_key(&id) {
                continue;
            }
            if let Some(file) = self.file(id)? {
                todo.extend(used(&file));
                all.insert(id, file);
            }
        }
        self.open = all.clone();
        Ok(all)
    }
}
