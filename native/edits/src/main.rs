// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `penpot-edits <file> <task.json> <renderer> <fonts> <new file> [<library>...]`: does the operations of a task in a file, without Penpot, and
//! says how long each part took. The libraries of the file are only read. A task has `steps`, and each step its `ops`.

use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use penpot_edits::{Alone, Session, operation::Operation};
use penpot_renderer::fonts::Catalog;
use penpot_renderer::module::Code;
use penpot_renderer::page::Stage;
use penpot_renderer::usage::usage;
use penpot_sync_engine::model::Files;
use penpot_sync_engine::value::Pool;
use penpot_update::Open;
use penpot_update::clock::Clock;
use penpot_update::disk::{read, write};
use penpot_update::fonts::{draw_booleans, known_fonts};
use penpot_update::needs::check;
use serde::Deserialize;

#[derive(Deserialize)]
struct Task {
    steps: Vec<Step>,
}

#[derive(Deserialize)]
struct Step {
    ops: Vec<Operation>,
}

fn run(arguments: &[String]) -> Result<()> {
    let [file, task, renderer, fonts, to, libraries @ ..] = arguments else {
        anyhow::bail!("say the file, the task, the folder of the renderer, the one of the fonts, the new file, and the libraries");
    };
    let renderer = Path::new(renderer);
    let mut clock = Clock::default();
    // What is not done yet is refused before anything else.
    let task: Task = serde_json::from_str(&std::fs::read_to_string(task)?)?;
    let mut pool = Pool::default();
    let file = clock.time("reading the file", || read(Path::new(file), &mut pool))?;
    let id = file.id;
    let mut files: Files = [(id, Arc::new(file))].into_iter().collect();
    for library in libraries {
        let library = clock.time("reading the libraries", || read(Path::new(library), &mut pool))?;
        files.insert(library.id, Arc::new(library));
    }
    drop(pool);
    check(&files[&id], &files)?;
    let google = std::fs::read_to_string(renderer.join("google-fonts.json"))?;
    let (catalog, known) = (Arc::new(Catalog::read(&google, &[])?), known_fonts(&google)?);
    let code = clock.time("starting", || Code::open(renderer, &renderer.join("compiled")))?;
    draw_booleans(renderer, &catalog, Path::new(fonts));
    let mut open = Open::new(files, id, Stage::new(&code, &catalog)?, Path::new(fonts))?;
    clock.time("opening the first page", || open.show())?;

    let mut session = Session::new(open, &known, Alone);
    for (number, step) in task.steps.iter().enumerate() {
        let start = Instant::now();
        clock
            .time("the steps", || session.step(&step.ops))
            .with_context(|| format!("step {}", number + 1))?;
        println!("{:>10.1} ms  step {}", start.elapsed().as_secs_f64() * 1000.0, number + 1);
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
    let value = clock.time("opening what changed", || session.finish(i64::try_from(now)?))?;
    clock.time("writing the file", || write(&value, Path::new(to)))?;
    for (part, took) in &clock.parts {
        println!("{:>10.1} ms  {part}", took.as_secs_f64() * 1000.0);
    }
    println!("{:>10} MB  at most", usage().peak_resident / 1_000_000);
    Ok(())
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match run(&arguments) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("refused: {why:#}");
            ExitCode::FAILURE
        }
    }
}
