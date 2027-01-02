// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What the program is asked: a file with a library and the files that take its changes.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Deserialize;

use crate::carrying::Keep;
use crate::team_fonts::TeamFont;

/// Each path starts where the file of the job is.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Job {
    /// The ones that the files take, in order. None for a file that uses none, or whose tokens are its own.
    #[serde(default)]
    pub libraries: Vec<Library>,
    /// The other ones that the files or these libraries use. They are only read.
    #[serde(default)]
    pub others: Vec<PathBuf>,
    /// The same as only one in `libraries`, with the next one.
    library: Option<PathBuf>,
    library_before: Option<PathBuf>,
    /// Without it the libraries are not taken again: the file only gets the values that its tokens have now.
    #[serde(default = "yes")]
    pub sync: bool,
    #[serde(default)]
    pub files: Vec<Wanted>,
    /// More files come while these are done, as `queue` reads them, and each one is answered when it ends.
    #[serde(default)]
    pub more: bool,
    /// Where what was done is written, as `answer` says it: in JSON if its name ends in `.json`, and in transit if not.
    pub answer: Option<PathBuf>,
    /// What changes in each file is said too, for a person, in an answer that is JSON.
    #[serde(default)]
    pub summary: bool,
    /// A folder with the files of the fonts.
    pub fonts: PathBuf,
    /// The ones of the team, also when there are none. Without this, a token with a font that is not known is refused.
    pub team_fonts: Option<Vec<TeamFont>>,
    /// The folder of the renderer.
    pub renderer: PathBuf,
    /// What the design says of itself, to look for its faults at the end. Without it nobody looks.
    pub verify: Option<PathBuf>,
    /// The layers of the copies that are not as their components take what these say.
    #[serde(default)]
    pub follow: bool,
    /// The rules of the design, that say which layers do not have to follow.
    #[serde(default)]
    pub rules: serde_json::Value,
    /// What a person had put in a layer of a copy that its component makes again, and that goes to the new one.
    #[serde(default)]
    pub keep: Vec<Keep>,
    /// What the guard lets pass.
    #[serde(default)]
    pub allow: Vec<String>,
    /// What only moved by rounding gets its numbers back.
    #[serde(default)]
    pub still: bool,
    /// Exactly as Penpot, also where this program does something else on purpose: see `differences`.
    #[serde(default)]
    pub strict: bool,
    /// How many files at once.
    #[serde(default = "one")]
    pub at_once: usize,
    /// And how many MB they can take together. One that is bigger goes alone.
    pub room: Option<usize>,
    /// Where the file of the job is.
    #[serde(skip)]
    folder: PathBuf,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Library {
    pub library: PathBuf,
    /// The library before its own changes, when it has any.
    pub library_before: Option<PathBuf>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wanted {
    pub file: PathBuf,
    /// How it was before the changes that it already has, when it is a library: with `verify`, the faults of then are said too.
    pub before: Option<PathBuf>,
    /// The path as it was written.
    #[serde(skip)]
    pub asked: PathBuf,
    /// Where the updated one goes. Without it, it is not written.
    pub to: Option<PathBuf>,
    /// Where the changes from one to the other go.
    pub changes: Option<PathBuf>,
}

fn yes() -> bool {
    true
}

fn one() -> usize {
    1
}

impl Job {
    pub fn read(path: &Path) -> Result<Self> {
        let written = std::fs::read_to_string(path).with_context(|| path.display().to_string())?;
        Self::parse(&written, path.parent().unwrap_or(Path::new("")))
    }

    /// `folder`: where its paths start.
    pub fn parse(written: &str, folder: &Path) -> Result<Self> {
        let mut job: Self = serde_json::from_str(written).context("reading the job")?;
        job.folder = folder.to_owned();
        let whole = |path: &mut PathBuf| *path = folder.join(&*path);
        [&mut job.fonts, &mut job.renderer].into_iter().for_each(whole);
        if let Some(library) = job.library.take() {
            anyhow::ensure!(job.libraries.is_empty(), "a job has \"library\" or \"libraries\", and not both");
            let library_before = job.library_before.take();
            job.libraries.push(Library { library, library_before });
        }
        for one in &mut job.libraries {
            [&mut one.library].into_iter().chain(&mut one.library_before).for_each(whole);
        }
        job.others.iter_mut().chain(&mut job.verify).chain(&mut job.answer).for_each(whole);
        job.files.iter_mut().for_each(|wanted| wanted.place(folder));
        anyhow::ensure!(
            !job.more || job.answer.is_none(),
            "with \"more\" each answer goes to the output, and \"answer\" cannot be there"
        );
        Ok(job)
    }

    /// One more file, as a line of JSON says it.
    pub fn more(&self, line: &str) -> Result<Wanted> {
        let mut wanted: Wanted = serde_json::from_str(line).context("reading a file that was asked")?;
        wanted.place(&self.folder);
        Ok(wanted)
    }
}

impl Wanted {
    fn place(&mut self, folder: &Path) {
        self.asked.clone_from(&self.file);
        self.file = folder.join(&self.file);
        self.to
            .iter_mut()
            .chain(&mut self.changes)
            .chain(&mut self.before)
            .for_each(|to| *to = folder.join(&*to));
    }
}
