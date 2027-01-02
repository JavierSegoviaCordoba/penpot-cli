// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What a file changes when it takes the update of a library: `generate-sync-file-changes` of `app.common.logic.libraries`.

mod attributes;
mod builder;
mod children;
mod clone;
mod component;
mod container;
mod duplicate;
pub(crate) mod find;
mod flex;
pub(crate) mod follow;
mod grid;
mod instance;
mod layers;
mod outcome;
pub(crate) mod place;
mod same;
mod text;
pub(crate) mod tokens;

pub use builder::Changes;
pub use clone::remap_cells;
pub use duplicate::{New, duplicate_main};
pub(crate) use instance::OF_ITS_PLACE;
pub use instance::{new_copy, new_copy_at};
pub use outcome::{Outcome, frames, outcome};

use std::collections::VecDeque;

use rayon::prelude::*;

use crate::cljs::Uuid;
use crate::model::{Change, Files};
use crate::refused::{Refused, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Assets {
    Components,
    Colors,
    Typographies,
}

/// What is asked.
#[derive(Clone, Copy, Debug)]
pub struct Task {
    /// The one that takes the update.
    pub file: Uuid,
    pub library: Uuid,
    /// Only these ones, or all.
    pub assets: Option<Assets>,
    /// Only this one of them, or all.
    pub asset: Option<Uuid>,
}

#[derive(Debug, Default)]
pub struct Answer {
    pub redo: Vec<Change>,
    /// What takes them back, in the order in which it is applied.
    pub undo: VecDeque<Change>,
}

/// Each kind of asset and each page starts from the file as it is, so all of them go at the same time.
pub fn sync(files: &Files, task: &Task) -> Result<Answer> {
    let file = files.get(&task.file).ok_or_else(|| Refused::new("the file is not there"))?;
    let all = [Assets::Components, Assets::Colors, Assets::Typographies];
    let asked: Vec<_> = all.into_iter().filter(|assets| task.assets.is_none_or(|only| only == *assets)).collect();
    let mut jobs = Vec::new();
    for assets in &asked {
        jobs.extend(file.old_components().map(|container| (*assets, container)));
    }
    for assets in asked {
        jobs.extend(file.containers().map(|container| (assets, container)));
    }
    let done: Result<Vec<_>> = jobs
        .into_par_iter()
        .map(|(assets, container)| container::sync_container(files, task, assets, container))
        .collect();
    let mut answer = Answer::default();
    for (redo, undo) in done? {
        answer.redo.extend(redo);
        for change in undo.into_iter().rev() {
            answer.undo.push_front(change);
        }
    }
    Ok(answer)
}
