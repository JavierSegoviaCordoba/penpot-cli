// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The libraries of a job, read once for all its files.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Result, ensure};
use penpot_sync_engine::cljs::Uuid;
use penpot_sync_engine::model::{File, Files};
use penpot_sync_engine::value::Pool;

use crate::disk::{read, same_bytes};
use crate::job::Job;

pub struct Libraries {
    pub files: Files,
    /// The ones that are taken, in order.
    pub taken: Vec<Uuid>,
    /// How some of them were before their own changes.
    pub before: Vec<File>,
}

impl Libraries {
    pub fn read(job: &Job) -> Result<Self> {
        let now: Vec<&Path> = job.libraries.iter().map(|one| &*one.library).collect();
        let before = job
            .libraries
            .iter()
            .filter_map(|one| Some((&*one.library, one.library_before.as_deref()?)));
        let before = before.map(|(now, before)| changed(now, before));
        let before: Vec<&Path> = before.filter_map(Result::transpose).collect::<Result<_>>()?;
        let (now, others, before) = std::thread::scope(|scope| {
            let before = scope.spawn(|| read_all(before));
            let others = scope.spawn(|| read_all(job.others.iter().map(PathBuf::as_path)));
            let now = read_all(now);
            let joined = |files: std::thread::Result<Result<Vec<File>>>| files.expect("reading a library");
            anyhow::Ok((now?, joined(others.join())?, joined(before.join())?))
        })?;
        let taken = now.iter().filter(|_| job.sync).map(|library| library.id).collect();
        let mut files = Files::default();
        for library in now.into_iter().chain(others) {
            let id = library.id;
            ensure!(files.insert(id, Arc::new(library)).is_none(), "the library {id} is said twice");
        }
        Ok(Self { files, taken, before })
    }
}

/// How a library was before, if it is not as it is now: then the one of now says the same.
fn changed<'a>(now: &Path, before: &'a Path) -> Result<Option<&'a Path>> {
    Ok((!same_bytes(now, before)?).then_some(before))
}

/// What is equal in two of them is kept once.
fn read_all<'a>(paths: impl IntoIterator<Item = &'a Path>) -> Result<Vec<File>> {
    let mut pool = Pool::default();
    paths.into_iter().map(|path| read(path, &mut pool)).collect()
}
