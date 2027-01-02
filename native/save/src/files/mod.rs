// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The files as the server has them, in the same copies on the disk that `penpot-cli` keeps, so that one copy serves both.

mod cache;
mod kept;
mod length;

use std::fs::File as DiskFile;
use std::io::BufReader;
use std::path::Path;

use anyhow::{Result, anyhow};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::transit;
use penpot_sync_engine::value::{Pool, Value};

pub use cache::Cache;

use crate::server::{Row, Server};
use crate::workspace::Workspace;

/// How many files are read while another one is worked on.
pub const FILES_AHEAD: usize = 2;

pub struct Downloads<'a> {
    pub server: &'a Server,
    pub cache: Option<Cache>,
    pub workspace: &'a Workspace,
}

/// A file in transit, from the disk.
pub fn read(path: &Path) -> Result<Value> {
    let source = BufReader::with_capacity(1 << 20, DiskFile::open(path).map_err(|why| anyhow!("{}: {why}", path.display()))?);
    transit::read_from(source, &mut Pool::default()).map_err(|why| anyhow!("{} cannot be read: {why}", path.display()))
}

/// What changes when a file does, as its answer and the list of its project say it.
fn about(build: &str, project: &Value, row: &Value) -> Value {
    let is_shared = row.get(Keyword::new("is-shared")).truthy();
    let modified = match row.get(kw::MODIFIED_AT) {
        Value::Date(at) => Value::Number(at as f64),
        other => other,
    };
    let same = [kw::ID, Keyword::new("revn"), Keyword::new("vern"), kw::NAME].map(|key| (key, row.get(key)));
    let others = [
        (Keyword::new("build"), build.into()),
        (Keyword::new("project-id"), project.clone()),
        (Keyword::new("is-shared"), is_shared.into()),
        (kw::MODIFIED_AT, modified),
    ];
    Value::map(same.into_iter().chain(others))
}

impl Downloads<'_> {
    /// What the server says now of a file whose project is known: a list of some KB instead of the whole file.
    fn about_now(&self, old: &Value) -> Option<Value> {
        let (project, id) = (old.get(Keyword::new("project-id")), old.get(kw::ID).as_uuid()?);
        let build = self.server.build().ok()??;
        let Row(row) = self.server.row(project.as_uuid()?, id).ok()??;
        Some(about(&build, &project, &row))
    }

    /// The copy of the disk, if it is still that one. Whatever is not sure is downloaded.
    fn kept(&self, cache: &Cache, id: Uuid) -> Option<Value> {
        let copy = cache.look(id)?;
        if self.about_now(copy.about())? != *copy.about() {
            return None;
        }
        let file = copy.read();
        if file.is_none() {
            cache.drop(id);
        }
        file
    }

    /// A file as the server has it now.
    pub fn file(&self, id: Uuid) -> Result<Value> {
        if let Some(file) = self.cache.as_ref().and_then(|cache| self.kept(cache, id)) {
            return Ok(file);
        }
        // The Penpot of before the answer: if it is changed meanwhile, what is kept is of nobody and is not used.
        let build = self.cache.as_ref().and_then(|_| self.server.build().ok().flatten());
        let text = self.workspace.fresh("file");
        self.server.file_to(id, &text)?;
        let file = read(&text)?;
        if let Some((cache, build)) = self.cache.as_ref().zip(build) {
            cache.keep(id, &about(&build, &file.get(Keyword::new("project-id")), &file), &text);
        }
        let _ = std::fs::remove_file(&text);
        Ok(file)
    }
}
