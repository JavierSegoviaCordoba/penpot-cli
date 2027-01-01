// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Does an update while it looks at what the page of Penpot did in the same one, commit by commit, and says the first differences of each step.
//!
//! against <file before> <library> <folder of the run> <build/native/renderer> [theirs]
//!
//! With `theirs`, each step starts from what Penpot had, so a difference is of that step alone.

mod differences;
mod record;
mod reports;
mod theirs;
mod timers;

use std::fs::File as DiskFile;
use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, Result};
use penpot_renderer::fonts::Catalog;
use penpot_renderer::module::Code;
use penpot_renderer::page::Stage;
use penpot_sync_engine::model::{File, Files};
use penpot_sync_engine::transit::read_from;
use penpot_sync_engine::value::{Pool, Value};
use penpot_update::clock::Clock;
use penpot_update::fonts::{known_fonts, read_font};
use penpot_update::{Open, update};

fn read(path: &Path, pool: &mut Pool) -> Result<Value> {
    let source = DiskFile::open(path).with_context(|| path.display().to_string())?;
    read_from(source, pool).map_err(|error| anyhow::anyhow!("{}: {error}", path.display()))
}

fn main() -> Result<()> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [before, library, run, renderer, rest @ ..] = &arguments[..] else {
        anyhow::bail!("say the file, the library, the folder of the run and the one of the renderer");
    };
    let (run, renderer) = (Path::new(run), Path::new(renderer));
    let mut pool = Pool::default();
    let file = File::new(read(Path::new(before), &mut pool)?)?;
    let library = File::new(read(Path::new(library), &mut pool)?)?;
    let (id, library_id) = (file.id, library.id);
    let follow = rest.iter().any(|one| one == "theirs");
    let mut theirs = theirs::Theirs::new(file.clone(), record::Record::read(run)?, follow);
    let files: Files = [file, library].into_iter().map(|file| (file.id, Arc::new(file))).collect();

    let catalog = Catalog::read(&std::fs::read_to_string(renderer.join("google-fonts.json"))?, &[])?;
    let code = Code::open(renderer, &renderer.join("compiled"))?;
    let known = known_fonts(&std::fs::read_to_string(renderer.join("google-fonts.json"))?)?;
    let mut stage = Stage::new(&code, &catalog)?;
    let pages: Vec<_> = files[&id].containers().map(|page| &page.objects).collect();
    stage.add_fonts(&pages, |_, source| read_font(&run.join("assets"), source))?;

    let mut open = Open::new(files.clone(), id, stage)?;
    let mut clock = Clock::default();
    update(&mut open, &files, library_id, &known, &mut clock, &mut theirs)?;
    reports::compare(&open, run)
}
