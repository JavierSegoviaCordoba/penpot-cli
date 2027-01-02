// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Does an update while it looks at what the page of Penpot did in the same one, commit by commit, and says the first differences of each step.
//!
//! against <file before> <library> <folder of the run> <build/native/renderer> [theirs] [tokens] [follow] [text] [component] [hidden]
//!
//! With `theirs`, each step starts from what Penpot had, so a difference is of that step alone. With `tokens`, the library was not taken. The other ones are
//! what the run was asked to do: to follow the components, and what it had to keep.

mod differences;
mod record;
mod reports;
mod rest;
mod theirs;
mod timers;

use std::fs::File as DiskFile;
use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, Result};
use penpot_renderer::fonts::Catalog;
use penpot_renderer::module::Code;
use penpot_renderer::page::Stage;
use penpot_sync_engine::cljs::{keep_these_ids_from_cells, use_numbered_ids};
use penpot_sync_engine::model::{File, Files};
use penpot_sync_engine::transit::read_from;
use penpot_sync_engine::value::{Pool, Value};
use penpot_update::carrying::Keep;
use penpot_update::clock::Clock;
use penpot_update::faults::{Said, Verify};
use penpot_update::fonts::{draw_booleans, known_fonts};
use penpot_update::{Ask, Open, update};

fn read(path: &Path, pool: &mut Pool) -> Result<Value> {
    let source = DiskFile::open(path).with_context(|| path.display().to_string())?;
    read_from(source, pool).map_err(|error| anyhow::anyhow!("{}: {error}", path.display()))
}

fn main() -> Result<()> {
    use_numbered_ids();
    keep_these_ids_from_cells();
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [before, library, run, renderer, options @ ..] = &arguments[..] else {
        anyhow::bail!("say the file, the library, the folder of the run and the one of the renderer");
    };
    let (run, renderer) = (Path::new(run), Path::new(renderer));
    let mut pool = Pool::default();
    let file = File::new(read(Path::new(before), &mut pool)?)?;
    let library = File::new(read(Path::new(library), &mut pool)?)?;
    let (id, library_id) = (file.id, library.id);
    let asked = |name: &str| options.iter().any(|one| one == name);
    let mut theirs = theirs::Theirs::new(file.clone(), record::Record::read(run)?, asked("theirs"));
    let files: Files = [file, library].into_iter().map(|file| (file.id, Arc::new(file))).collect();

    let catalog = Arc::new(Catalog::read(&std::fs::read_to_string(renderer.join("google-fonts.json"))?, &[])?);
    let code = Code::open(renderer, &renderer.join("compiled"))?;
    let known = known_fonts(&std::fs::read_to_string(renderer.join("google-fonts.json"))?)?;
    let fonts = run.join("assets");
    draw_booleans(renderer, &catalog, &fonts);
    let mut open = Open::new(files.clone(), id, Stage::new(&code, &catalog)?, &fonts)?;
    let taken: Vec<_> = (!asked("tokens")).then_some(library_id).into_iter().collect();
    let rules = Verify::new(&Said::default())?;
    let kinds = [("text", Keep::Text), ("component", Keep::Component), ("hidden", Keep::Hidden)];
    let keep: Vec<Keep> = kinds.into_iter().filter(|(name, _)| asked(name)).map(|(_, kind)| kind).collect();
    let mut clock = Clock::default();
    let ask = Ask {
        libraries: &taken,
        fonts: &known,
        follow: asked("follow").then_some(&rules),
        keep: &keep,
    };
    update(&mut open, &ask, &mut clock, &mut theirs)?;
    rest::compare(&open, run)?;
    reports::compare(&open, run)
}
