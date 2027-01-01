// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `penpot-update <folder>`: takes the changes of a library in a file, without Penpot, and says how long each part took. The folder has
//! `file.transit`, `library.transit`, `library-before.transit`, the folders `fonts` and `renderer`, and gets `updated.transit`.
//!
//! `--allow <kind>`: something that the guard lets pass. `--still`: what only moved by rounding gets its numbers back.

use std::fs::File as DiskFile;
use std::io::{BufWriter, Write as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use anyhow::{Context, Result, anyhow, bail};
use penpot_checks::guard::Allow;
use penpot_renderer::fonts::Catalog;
use penpot_renderer::module::Code;
use penpot_renderer::page::Stage;
use penpot_renderer::usage::usage;
use penpot_sync_engine::model::{File, Files};
use penpot_sync_engine::transit::{read_from, write_to};
use penpot_sync_engine::value::{Pool, Value};
use penpot_update::clock::Clock;
use penpot_update::fonts::{known_fonts, read_font};
use penpot_update::{Alone, Open, guarded, update};

#[derive(Default)]
struct Options {
    folder: PathBuf,
    allow: Allow,
    still: bool,
}

fn options() -> Result<Options> {
    let mut options = Options::default();
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        match &*argument {
            "--still" => options.still = true,
            "--allow" => {
                let kind = arguments.next().context("say what is allowed")?;
                options
                    .allow
                    .add(&kind)
                    .with_context(|| format!("\"{kind}\" is not something that can be allowed"))?;
            }
            folder => options.folder = folder.into(),
        }
    }
    if options.folder.as_os_str().is_empty() {
        bail!("say the folder");
    }
    Ok(options)
}

fn read(path: &Path, pool: &mut Pool) -> Result<File> {
    let source = DiskFile::open(path).with_context(|| path.display().to_string())?;
    let value = read_from(source, pool).map_err(|error| anyhow!("{}: {error}", path.display()))?;
    Ok(File::new(value)?)
}

fn write(value: &Value, path: &Path) -> Result<()> {
    let mut sink = BufWriter::new(DiskFile::create(path)?);
    write_to(value, &mut sink).map_err(|error| anyhow!("{}: {error}", path.display()))?;
    Ok(sink.flush()?)
}

fn main() -> Result<()> {
    let start = Instant::now();
    let Options { folder, allow, still } = options()?;
    let mut clock = Clock::default();

    let [file, library, library_before] = clock.time("reading the files", || {
        let mut pool = Pool::default();
        let mut one = |name: &str| read(&folder.join(name), &mut pool);
        anyhow::Ok([one("file.transit")?, one("library.transit")?, one("library-before.transit")?])
    })?;
    let (id, library_id) = (file.id, library.id);
    let files: Files = [file, library].into_iter().map(|file| (file.id, Arc::new(file))).collect();

    let renderer = folder.join("renderer");
    let (catalog, known, code) = clock.time("starting the renderer", || {
        let google = std::fs::read_to_string(renderer.join("google-fonts.json"))?;
        let code = Code::open(&renderer, &renderer.join("compiled"))?;
        anyhow::Ok((Catalog::read(&google, &[])?, known_fonts(&google)?, code))
    })?;
    let stage = clock.time("starting the renderer", || {
        let mut stage = Stage::new(&code, &catalog)?;
        let pages: Vec<_> = files[&id].containers().map(|page| &page.objects).collect();
        stage.add_fonts(&pages, |_, source| read_font(&folder.join("fonts"), source))?;
        anyhow::Ok(stage)
    })?;

    let mut open = Open::new(files.clone(), id, stage)?;
    update(&mut open, &files, library_id, &known, &mut clock, &mut Alone)?;
    clock.time("guard", || guarded(&open, &files, &library_before, &allow))?;
    if still {
        let given = clock.time("numbers given back", || open.give_back(&files));
        println!("{given} layers get numbers back");
    }
    clock.time("writing the file", || write(&open.value()?, &folder.join("updated.transit")))?;

    for (part, took) in &clock.parts {
        println!("{:>8.1} ms  {part}", took.as_secs_f64() * 1000.0);
    }
    println!("{:>8.1} ms  in all", start.elapsed().as_secs_f64() * 1000.0);
    println!("{:>8} MB  at most", usage().peak_resident / 1_000_000);
    Ok(())
}
