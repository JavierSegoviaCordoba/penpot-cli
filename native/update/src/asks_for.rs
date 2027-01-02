// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What a job needs before it starts, so that who starts the program brings it: the fonts of its texts, and the libraries that nobody gave.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Mutex;

use anyhow::Result;
use penpot_renderer::fonts::{Catalog, Source};
use penpot_sync_engine::cljs::Uuid;
use penpot_sync_engine::model::{File, Objects};
use penpot_sync_engine::value::Pool;
use serde_json::{Value as Json, json};

use crate::disk::read;
use crate::job::Job;
use crate::{needs, team_fonts};

#[derive(Default)]
struct Found {
    /// The files of the job.
    given: BTreeSet<String>,
    /// The ones that they use.
    used: BTreeSet<String>,
    /// Whose each font is, and its address there.
    fonts: BTreeSet<(&'static str, String)>,
}

fn fonts(file: &File, catalog: &Catalog) -> Vec<(&'static str, String)> {
    let pages: Vec<&Objects> = file.containers().map(|container| &container.objects).collect();
    let faces = catalog.faces(&pages, |page| page.ids().collect());
    let sources = faces.iter().filter_map(|face| catalog.source(face));
    let whose = |source: &Source| match source {
        Source::Builtin(address) => ("penpot", address.to_string()),
        Source::Google(address) => ("google", address.to_string()),
        Source::Custom(address) => ("team", address.to_string()),
    };
    sources.map(whose).collect()
}

/// {fonts: [{of, address}], libraries: [id]}.
pub fn of(job: &Job) -> Result<Json> {
    let google = std::fs::read_to_string(job.renderer.join("google-fonts.json"))?;
    let catalog = Catalog::read(&google, &team_fonts::custom(job.team_fonts.as_deref().unwrap_or_default())?)?;
    let files = job.files.iter().map(|wanted| wanted.file.clone());
    let libraries = job.libraries.iter().map(|one| one.library.clone());
    let all: Vec<PathBuf> = files.chain(libraries).chain(job.others.iter().cloned()).collect();
    let (todo, found) = (Mutex::new(all), Mutex::new(Found::default()));
    let next = || todo.lock().expect("the files").pop();
    let work = || -> Result<()> {
        while let Some(path) = next() {
            let file = read(&path, &mut Pool::default())?;
            let (fonts, used) = (fonts(&file, &catalog), needs::used(&file));
            let mut found = found.lock().expect("what was found");
            found.given.insert(file.id.to_string());
            found.fonts.extend(fonts);
            found.used.extend(used.iter().map(Uuid::to_string));
        }
        Ok(())
    };
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..job.at_once.max(1)).map(|_| scope.spawn(work)).collect();
        workers.into_iter().try_for_each(|worker| worker.join().expect("a worker"))
    })?;
    let Found { given, used, fonts } = found.into_inner().expect("what was found");
    let fonts: Vec<_> = fonts.into_iter().map(|(of, address)| json!({ "of": of, "address": address })).collect();
    let libraries: Vec<_> = used.difference(&given).collect();
    Ok(json!({ "fonts": fonts, "libraries": libraries }))
}
