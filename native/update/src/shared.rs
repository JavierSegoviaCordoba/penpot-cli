// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What all the files of a job use, read once, and the work of one file with it.

use std::sync::Arc;

use anyhow::{Context, Result};
use penpot_checks::guard::Allow;
use penpot_checks::verify::Report;
use penpot_renderer::fonts::Catalog;
use penpot_renderer::module::Code;
use penpot_renderer::page::Stage;
use penpot_sync_engine::model::{File, Files};
use penpot_sync_engine::value::Pool;
use penpot_tokens::fonts::Fonts;

use crate::clock::Clock;
use crate::disk::{read, write};
use crate::faults::Verify;
use crate::fonts::{known_fonts, read_font};
use crate::job::{Job, Wanted};
use crate::{Alone, Open, guarded, update};

pub struct Shared {
    job: Job,
    library: Arc<File>,
    library_before: Option<File>,
    catalog: Catalog,
    known: Fonts,
    code: Code,
    verify: Option<Verify>,
    allow: Allow,
}

pub struct Done {
    pub clock: Clock,
    pub report: Option<Report>,
    /// The layers that got their numbers back.
    pub given_back: usize,
}

impl Shared {
    pub fn new(job: Job, clock: &mut Clock) -> Result<Self> {
        let (library, library_before) = clock.time("reading the library", || {
            let mut pool = Pool::default();
            let before = job.library_before.as_deref();
            let before = before.map(|path| read(path, &mut pool)).transpose()?;
            anyhow::Ok((Arc::new(read(&job.library, &mut pool)?), before))
        })?;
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
            Ok(Self {
                library,
                library_before,
                catalog: Catalog::read(&google, &[])?,
                known: known_fonts(&google)?,
                code: Code::open(&job.renderer, &job.renderer.join("compiled"))?,
                verify: verify.transpose()?,
                allow,
                job,
            })
        })
    }

    pub fn job(&self) -> &Job {
        &self.job
    }

    pub fn update(&self, wanted: &Wanted) -> Result<Done> {
        let mut clock = Clock::default();
        let file = clock.time("reading the file", || read(&wanted.file, &mut Pool::default()))?;
        let (id, library) = (file.id, self.library.id);
        let files: Files = [(library, self.library.clone()), (id, Arc::new(file))].into_iter().collect();

        let stage = clock.time("starting the renderer", || {
            let mut stage = Stage::new(&self.code, &self.catalog)?;
            let pages: Vec<_> = files[&id].containers().map(|page| &page.objects).collect();
            stage.add_fonts(&pages, |_, source| read_font(&self.job.fonts, source))?;
            anyhow::Ok(stage)
        })?;
        let mut open = Open::new(files.clone(), id, stage)?;
        update(&mut open, &files, library, &self.known, &mut clock, &mut Alone)?;
        clock.time("guard", || guarded(&open, &files, self.library_before.as_ref(), &self.allow))?;
        let verify = self.verify.as_ref();
        let report = clock.time("faults at the end", || verify.map(|verify| open.faults(verify)).transpose())?;
        let given_back = if self.job.still {
            clock.time("numbers given back", || open.give_back(&files))
        } else {
            0
        };
        if let Some(to) = &wanted.to {
            clock.time("writing the file", || write(&open.value()?, to))?;
        }
        Ok(Done { clock, report, given_back })
    }
}
