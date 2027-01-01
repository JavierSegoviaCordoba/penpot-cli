// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What the program is asked: a file with a library and the files that take its changes.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Deserialize;

/// Each path starts where the file of the job is.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Job {
    pub library: PathBuf,
    /// The library before its own changes, when it has any.
    pub library_before: Option<PathBuf>,
    pub files: Vec<Wanted>,
    /// Where what was done is written, as `answer` says it.
    pub answer: Option<PathBuf>,
    /// A folder with the files of the fonts.
    pub fonts: PathBuf,
    /// The folder of the renderer.
    pub renderer: PathBuf,
    /// What the design says of itself, to look for its faults at the end. Without it nobody looks.
    pub verify: Option<PathBuf>,
    /// What the guard lets pass.
    #[serde(default)]
    pub allow: Vec<String>,
    /// What only moved by rounding gets its numbers back.
    #[serde(default)]
    pub still: bool,
    /// How many files at once.
    #[serde(default = "one")]
    pub at_once: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wanted {
    pub file: PathBuf,
    /// The path as it was written.
    #[serde(skip)]
    pub asked: PathBuf,
    /// Where the updated one goes. Without it, it is not written.
    pub to: Option<PathBuf>,
}

fn one() -> usize {
    1
}

impl Job {
    pub fn read(path: &Path) -> Result<Self> {
        let written = std::fs::read_to_string(path).with_context(|| path.display().to_string())?;
        let mut job: Self = serde_json::from_str(&written).context("reading the job")?;
        let folder = path.parent().unwrap_or(Path::new(""));
        let whole = |path: &mut PathBuf| *path = folder.join(&*path);
        [&mut job.library, &mut job.fonts, &mut job.renderer].into_iter().for_each(whole);
        job.library_before
            .iter_mut()
            .chain(&mut job.verify)
            .chain(&mut job.answer)
            .for_each(whole);
        for wanted in &mut job.files {
            wanted.asked.clone_from(&wanted.file);
            whole(&mut wanted.file);
            wanted.to.iter_mut().for_each(whole);
        }
        Ok(job)
    }
}
