// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `download`: files of the server, to the copies that `penpot-cli` keeps or to a folder.

use std::path::Path;

use anyhow::{Context as _, Result};
use penpot_sync_engine::cljs::{Keyword, Uuid};
use penpot_sync_engine::value::Value;
use serde_json::{Value as Json, json};

use super::job::{self, Download};
use super::plain::plain;
use super::tools::Tools;
use crate::ahead::read_ahead;
use crate::ending::State;
use crate::files::{Downloads, is_not_there};

/// How many come at the same time.
const TOGETHER: usize = 4;
const SAID: [&str; 7] = ["id", "name", "revn", "vern", "project-id", "team-id", "is-shared"];

fn one(downloads: &Downloads, id: Uuid, to: Option<&Path>) -> Result<Json> {
    let path = to.map(|folder| folder.join(format!("{id}.transit")));
    let file = match &path {
        Some(path) => downloads.copy(id, path)?,
        None => downloads.file(id)?,
    };
    let mut said = plain(&Value::map(SAID.map(Keyword::new).map(|key| (key, file.get(key)))));
    if let Some(path) = path {
        said["path"] = json!(path);
    }
    Ok(said)
}

/// The ones that are going to be written. A write of before that was cut in them goes back now, as the files would be others after it, and if somebody has
/// one open it is known before anything is downloaded.
fn look_at_free(job: &Download, tools: &Tools) -> Result<()> {
    if job.free.is_empty() {
        return Ok(());
    }
    let free = job.free.iter().map(|(id, name)| Ok((job::id(id)?, name.as_str())));
    let free: Vec<_> = free.collect::<Result<_>>()?;
    let mut writer = tools.writer(job::ids(&job.ours)?)?;
    writer.return_cut_ones_of(&free.iter().map(|(id, _)| *id).collect::<Vec<_>>())?;
    writer.check_free(free)
}

pub fn download(job: Download) -> Result<Json> {
    let tools = Tools::open()?;
    let ids = job::ids(&job.files)?;
    look_at_free(&job, &tools)?;
    if let Some(folder) = &job.to {
        std::fs::create_dir_all(folder).with_context(|| folder.display().to_string())?;
    }
    let downloads = tools.downloads();
    let (mut files, mut missing) = (Vec::new(), Vec::new());
    let get = |id: &Uuid| match one(&downloads, *id, job.to.as_deref()) {
        Ok(said) => {
            tools.server.say(&format!("\"{}\" is here", said["name"].as_str().unwrap_or_default()));
            Ok(Some(said))
        }
        Err(error) if is_not_there(&error) => Ok(None),
        Err(error) => Err(error),
    };
    let done = read_ahead(&ids, TOGETHER, get, |id, file| {
        match file {
            Some(file) => files.push(file),
            None => missing.push(id.to_string()),
        }
        Ok(())
    });
    done.map_err(|why| State::NothingWritten.stop(format!("a file could not be downloaded: {why:#}")))?;
    Ok(json!({ "files": files, "missing": missing }))
}
