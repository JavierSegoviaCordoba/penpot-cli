// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `undo` and `finish`.

use anyhow::Result;
use serde_json::{Value as Json, json};

use super::tools::Tools;
use super::{answer, job};
use crate::undo::{marks_of, prepare_undo};

pub fn undo(job: job::Undo) -> Result<Json> {
    let tools = Tools::open()?;
    let mut writer = tools.writer(job::ids(&job.ours)?)?;
    let about = job::about(job.record);
    let undo = prepare_undo(&mut writer, &tools.downloads(), job.job.as_deref(), &marks_of(&job.marks), job.dry, about)?;
    let undone = undo.job.clone();
    let mut answer = if job.dry {
        answer::dry(Vec::new(), &undo.ready)
    } else {
        answer::written(&undo.write(&mut writer)?)
    };
    answer["undoes"] = undone.into();
    Ok(answer)
}

pub fn finish(job: job::Finish) -> Result<Json> {
    let tools = Tools::open()?;
    let mut writer = tools.writer(job::ids(&job.ours)?)?;
    let ended = writer.finish()?;
    let say = |record: &crate::history::Record| json!({ "job": record.id, "state": record.state, "why": record.why });
    Ok(json!({ "returned": ended.iter().map(say).collect::<Vec<_>>() }))
}
