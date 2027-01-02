// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What all the files of a job use, read once, and the work of one file with it.

use std::sync::Arc;

use anyhow::{Context, Result};
use penpot_checks::design::Design;
use penpot_checks::guard::Allow;
use penpot_checks::verify::Report;
use penpot_renderer::fonts::Catalog;
use penpot_renderer::module::Code;
use penpot_renderer::page::Stage;
use penpot_sync_engine::cljs::{Keyword, Uuid};
use penpot_sync_engine::model::Files;
use penpot_sync_engine::value::Pool;
use penpot_tokens::fonts::Fonts;

use crate::clock::Clock;
use crate::differences::Differences;
use crate::disk::{read, write};
use crate::faults::{Said, Verify};
use crate::fonts::{draw_booleans, known_fonts};
use crate::job::{Job, Wanted};
use crate::libraries::Libraries;
use crate::needs::check;
use crate::update::Asked;
use crate::{Alone, Ask, Open, guarded, reason, same_ids, summary, team_fonts, unknown_fonts, update};

pub struct Shared {
    job: Job,
    libraries: Libraries,
    catalog: Arc<Catalog>,
    known: Fonts,
    code: Code,
    verify: Option<Verify>,
    follow: Option<Verify>,
    allow: Allow,
}

pub struct Done {
    pub clock: Clock,
    pub report: Option<Report>,
    /// The faults that a library had before.
    pub had: Option<Report>,
    pub asked: Asked,
    /// The layers that got their numbers back.
    pub given_back: usize,
    /// How many changes were written.
    pub changes: Option<usize>,
    pub summary: Option<serde_json::Value>,
}

impl Shared {
    pub fn new(job: Job, clock: &mut Clock) -> Result<Self> {
        let libraries = clock.time("reading the library", || Libraries::read(&job))?;
        clock.time("starting", || {
            let google = std::fs::read_to_string(job.renderer.join("google-fonts.json"))?;
            let verify = job.verify.as_deref().map(|path| {
                let said = std::fs::read_to_string(path).with_context(|| path.display().to_string())?;
                Verify::new(&serde_json::from_str(&said)?)
            });
            let mut allow = Allow::default();
            for kind in &job.allow {
                allow
                    .add(kind)
                    .with_context(|| format!("\"{kind}\" is not something that can be allowed"))?;
            }
            let team = job.team_fonts.as_deref().unwrap_or_default();
            let mut known = known_fonts(&google)?;
            known.0.extend(team_fonts::known(team));
            let follow = job.follow.then(|| {
                let rules = job.rules.clone();
                Verify::new(&Said { rules, ..Said::default() })
            });
            let catalog = Arc::new(Catalog::read(&google, &team_fonts::custom(team)?)?);
            draw_booleans(&job.renderer, &catalog, &job.fonts);
            Ok(Self {
                libraries,
                catalog,
                known,
                code: Code::open(&job.renderer, &job.renderer.join("compiled"))?,
                verify: verify.transpose()?,
                follow: follow.transpose()?,
                allow,
                job,
            })
        })
    }

    pub fn job(&self) -> &Job {
        &self.job
    }

    /// Why a file was refused, for a person.
    pub fn named(&self, why: &str, wanted: &Wanted) -> String {
        let file = read(&wanted.file, &mut Pool::default()).ok();
        let libraries = self.libraries.files.values().map(|library| &**library);
        reason::named(why, file.iter().chain(libraries))
    }

    pub fn update(&self, wanted: &Wanted) -> Result<Done> {
        let mut clock = Clock::default();
        let file = clock.time("reading the file", || read(&wanted.file, &mut Pool::default()))?;
        let id = file.id;
        let mut files = self.libraries.files.clone();
        files.insert(id, Arc::new(file));

        check(&files[&id], &files)?;
        same_ids::check(&files[&id])?;
        let mut open = clock.time("starting the renderer", || {
            Open::new(files.clone(), id, Stage::new(&self.code, &self.catalog)?, &self.job.fonts)
        })?;
        if !self.job.strict {
            open.differences = Differences::AGREED;
        }
        let ask = Ask {
            libraries: &self.libraries.taken,
            fonts: &self.known,
            follow: self.follow.as_ref(),
            keep: &self.job.keep,
        };
        let asked = update(&mut open, &ask, &mut clock, &mut Alone)?;
        clock.time("guard", || guarded(&open, &files, &self.libraries.before, &self.allow))?;
        let verify = self.verify.as_ref();
        let report = clock.time("faults at the end", || verify.map(|verify| open.faults(verify)).transpose())?;
        let had = clock
            .time("faults before", || verify.map(|verify| had(verify, &files, id, wanted)).transpose())?
            .flatten();
        let given_back = if self.job.still {
            clock.time("numbers given back", || open.give_back(&files))
        } else {
            0
        };
        if self.job.team_fonts.is_none() {
            unknown_fonts::check(&open, &files)?;
        }
        if let Some(to) = &wanted.to {
            clock.time("writing the file", || write(&open.value()?, to))?;
        }
        let mut changes = None;
        if let Some(to) = &wanted.changes {
            clock.time("writing the changes", || {
                let all = open.changes(&files)?;
                changes = all.items().map(<[_]>::len);
                write(&all, to)
            })?;
        }
        let summary = self.job.summary.then(|| clock.time("what changes", || summary::of(&open, &files[&id])));
        Ok(Done {
            clock,
            report,
            had,
            asked,
            given_back,
            changes,
            summary,
        })
    }
}

/// What was wrong in a library before its changes. Nothing for a file that is not one.
fn had(verify: &Verify, files: &Files, id: Uuid, wanted: &Wanted) -> Result<Option<Report>> {
    if !files[&id].value.get(Keyword::new("is-shared")).truthy() {
        return Ok(None);
    }
    let mut files = files.clone();
    if let Some(before) = &wanted.before {
        let before = read(before, &mut Pool::default())?;
        anyhow::ensure!(before.id == id, "the file of before is another one: {}", before.id);
        files.insert(id, Arc::new(before));
    }
    verify.faults_of_before(&Design::new(&files, id)?, &files, id).map(Some)
}
