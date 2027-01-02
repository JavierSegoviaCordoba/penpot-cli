// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `save` and `download`.

use std::path::PathBuf;
use std::sync::Arc;
use std::thread;

use anyhow::{Context, Result, anyhow, bail, ensure};
use penpot_checks::guard::{Allow, Problem};
use penpot_sync_engine::cljs::{Keyword, Uuid};
use penpot_sync_engine::model::File;
use penpot_sync_engine::value::Value;
use rustc_hash::FxHashMap;
use serde_json::{Value as Json, json};

use super::answer;
use super::job::{self, Save, SaveFile};
use super::plain::plain;
use super::shelf::Shelf;
use super::tools::Tools;
use crate::ending::State as Ending;
use crate::files::read;
use crate::ready::{After, Guard, Prepared, Ready, Wanted, prepare};
use crate::state::State;
use crate::write::Writer;

/// Makes the files of a job ready, one after another.
struct Preparing<'a> {
    tools: &'a Tools,
    shelf: Shelf<'a>,
    allow: Allow,
    what: Option<String>,
    /// The files that the job has made ready, as they were, by their id.
    before: FxHashMap<Uuid, PathBuf>,
    problems: Vec<(String, Problem)>,
}

fn with_problems(problems: &[(String, Problem)]) -> Vec<Json> {
    let say = |(file, problem): &(String, Problem)| {
        let mut said = plain(&problem.to_value());
        said["file"] = json!(file);
        // Only for who allows it.
        said.as_object_mut().map(|said| said.remove("in"));
        said
    };
    problems.iter().map(say).collect()
}

/// A file as it was read and how it has to end. They are big, so that when both are on the disk they are read at the same time.
fn open(job: &SaveFile, id: Uuid, shelf: &Shelf) -> Result<(Arc<File>, State, After)> {
    let before = || {
        let file = match &job.before {
            Some(path) => read(path)?,
            None => shelf.download(id)?,
        };
        let file = Arc::new(File::new(file)?);
        ensure!(file.id == id, "the file of before is another one");
        let state = State::of(&file)?;
        anyhow::Ok((file, state))
    };
    match (&job.changes, &job.after) {
        (Some(path), None) => {
            let (file, state) = before()?;
            let changes = read(path)?;
            let after = After::changes(&state, changes.items().context("the changes are not a list")?.to_vec())?;
            Ok((file, state, after))
        }
        (None, Some(path)) => {
            let (before, after) = thread::scope(|scope| {
                let after = scope.spawn(|| State::read(&read(path)?));
                (before(), after.join())
            });
            let (file, state) = before?;
            let after = after.map_err(|_| anyhow!("the file of after could not be read"))??;
            ensure!(after.id()? == id, "the file of after is another one");
            Ok((file, state, After::file(after)))
        }
        _ => bail!("a file has either its changes or how it has to be"),
    }
}

impl Preparing<'_> {
    fn prepare(&mut self, job: &SaveFile, is_used: bool, writer: &mut Writer) -> Result<Option<Ready>> {
        let id = job::id(&job.id)?;
        writer.watch(id);
        let (file, before, after) = open(job, id, &self.shelf)?;
        writer.server.say(&format!("making \"{}\" ready", before.name()));
        let ends = File::new(after.state.to_value())?;
        let mut files = self.shelf.libraries(&[&ends, &file])?;
        if is_used {
            self.keep(id, job, &file, &ends)?;
        }
        drop(ends);
        let libraries = files.keys().filter_map(|id| self.before.get(id));
        let libraries: Vec<_> = libraries.map(|path| Ok(File::new(read(path)?)?)).collect::<Result<_>>()?;
        files.insert(id, file);
        let name = before.name().to_owned();
        drop(before);
        let wanted = Wanted {
            files: &files,
            id,
            after,
            what: self.what.clone(),
            exact: false,
            guard: Some(Guard {
                libraries_before: &libraries,
                asked: &job.asked()?,
                allow: &self.allow,
            }),
        };
        match prepare(wanted, &writer.desk)? {
            Prepared::Nothing => Ok(None),
            Prepared::Ready(ready) => Ok(Some(*ready)),
            Prepared::Problems(problems) => {
                self.problems.extend(problems.into_iter().map(|problem| (name.clone(), problem)));
                Ok(None)
            }
        }
    }

    /// The files that use this one see it as it would be.
    fn keep(&mut self, id: Uuid, job: &SaveFile, before: &File, after: &File) -> Result<()> {
        let path = match &job.before {
            Some(path) => path.clone(),
            None => {
                let path = self.tools.fresh("before");
                crate::server::write(&before.value, &path)?;
                path
            }
        };
        self.before.insert(id, path);
        let path = match &job.after {
            Some(path) => path.clone(),
            None => {
                let path = self.tools.fresh("after");
                crate::server::write(&after.value, &path)?;
                path
            }
        };
        self.shelf.put(id, path);
        Ok(())
    }
}

pub fn save(job: Save) -> Result<Json> {
    let allow = job.allow()?;
    let taken = job.taken()?;
    let tools = Tools::open()?;
    let mut writer = tools.writer(job::ids(&job.ours)?)?;
    let ids: Vec<_> = job.files.iter().map(|file| job::id(&file.id)).collect::<Result<_>>()?;
    if !job.dry {
        writer.return_cut_ones_of(&ids)?;
    }
    let mut preparing = Preparing {
        tools: &tools,
        shelf: Shelf::new(tools.downloads(), &job.libraries)?,
        allow,
        what: job.what.clone(),
        before: FxHashMap::default(),
        problems: Vec::new(),
    };
    let mut ready = Vec::new();
    for (at, file) in job.files.iter().enumerate() {
        // Only one that comes before others can be a library of them.
        ready.extend(preparing.prepare(file, at + 1 < job.files.len(), &mut writer)?);
    }
    let problems = with_problems(&preparing.problems);
    if job.dry {
        return Ok(answer::dry(problems, &ready));
    }
    if !problems.is_empty() {
        let why = format!("it would do {} things that nobody asked for", problems.len());
        return Ok(json!({ "state": Ending::NothingWritten, "why": why, "problems": problems }));
    }
    drop(preparing);
    let written = writer.write_all(ready, &taken, job::about(job.record))?;
    Ok(answer::written(&written))
}

/// Brings the files to the cache. Gives what the server says of each one.
pub fn download(job: job::Download) -> Result<Json> {
    let tools = Tools::open()?;
    let downloads = tools.downloads();
    let mut files = Vec::new();
    for id in job::ids(&job.files)? {
        let file = downloads.file(id)?;
        let keys = ["id", "name", "revn", "vern", "project-id"].map(Keyword::new);
        files.push(plain(&Value::map(keys.map(|key| (key, file.get(key))))));
    }
    Ok(json!({ "files": files }))
}
