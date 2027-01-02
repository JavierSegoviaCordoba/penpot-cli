// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Does the operations of a job while it looks at what the page of Penpot did in the same one, commit by commit, and says the first differences of each one.
//!
//! against <file before> <folder of the run> <build/native/renderer> <first step> <last step> [<new file> [own-order]]
//!
//! The new file is for `oracle.js files`, which compares it whole. With `own-order` nobody looks: the work goes in its usual order, only with the ids
//! of Penpot.

mod cells;
#[path = "../../../update/examples/against/differences.rs"]
mod differences;
mod lines;
mod record;
mod theirs;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use anyhow::{Context, Result};
use penpot_edits::{Alone, Session, operation::Operation};
use penpot_renderer::fonts::Catalog;
use penpot_renderer::module::Code;
use penpot_renderer::page::Stage;
use penpot_sync_engine::cljs::{Uuid, keep_these_ids_from_cells, use_these_ids};
use penpot_sync_engine::model::{File, Files};
use penpot_sync_engine::value::Pool;
use penpot_update::Open;
use penpot_update::disk::{read, write};
use penpot_update::fonts::{draw_booleans, known_fonts};
use serde::Deserialize;

#[derive(Deserialize)]
struct Task {
    /// The ones that are not done here can have operations that only Penpot knows.
    steps: Vec<serde_json::Value>,
    /// What operations of before called their layers.
    names: Option<BTreeMap<String, String>>,
    /// The files of the run by id: this one and its libraries.
    given: Option<BTreeMap<String, String>>,
}

#[derive(Deserialize)]
struct Step {
    ops: Vec<Operation>,
}

fn main() -> Result<()> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let (arguments, to) = arguments.split_at(arguments.len().min(5));
    let own_order = to.get(1).is_some_and(|word| word == "own-order");
    let to = to.first().map(Path::new);
    let [before, run, renderer, first, last] = arguments else {
        anyhow::bail!("say the file, the folder of the run, the one of the renderer, and the first and the last step");
    };
    let (run, renderer) = (Path::new(run), Path::new(renderer));
    let (first, last): (usize, usize) = (first.parse()?, last.parse()?);
    let mut pool = Pool::default();
    let mut file: File = read(Path::new(before), &mut pool)?;
    let mut record = record::Record::read(run, &mut pool)?;
    record.skip(first, &mut file)?;
    use_these_ids(record.new_ids());
    keep_these_ids_from_cells();
    let id = file.id;
    let theirs = theirs::Theirs::new(file.clone(), record);
    let task: Task = serde_json::from_str(&std::fs::read_to_string(run.join("task.json"))?)?;
    let mut files: Files = [(id, Arc::new(file))].into_iter().collect();
    for (library, path) in task.given.iter().flatten() {
        if Uuid::parse(library) != Some(id) {
            let library: File = read(Path::new(path), &mut pool)?;
            files.insert(library.id, Arc::new(library));
        }
    }

    let google = std::fs::read_to_string(renderer.join("google-fonts.json"))?;
    let catalog = Arc::new(Catalog::read(&google, &[])?);
    let code = Code::open(renderer, &renderer.join("compiled"))?;
    let known = known_fonts(&google)?;
    let stage = Stage::new(&code, &catalog)?;
    let fonts = run.join("assets");
    draw_booleans(renderer, &catalog, &fonts);
    let mut open = Open::new(files, id, stage, &fonts)?;
    open.show()?;

    let steps = task.steps.into_iter().enumerate().take(last + 1).skip(first);
    let steps = steps.map(|(number, step)| Ok((number, serde_json::from_value::<Step>(step)?)));
    let steps = steps.collect::<Result<Vec<_>>>()?;
    let names = task.names.unwrap_or_default().into_iter();
    let names = names.filter_map(|(name, id)| Some((name, Uuid::parse(&id)?)));
    if !own_order {
        let mut session = Session::new(open, &known, theirs);
        names.for_each(|(name, id)| session.name(name, id));
        for (number, step) in &steps {
            let start = Instant::now();
            session.step(&step.ops).with_context(|| format!("step {number}"))?;
            println!("== step {number}: {:.1} s with the comparison", start.elapsed().as_secs_f64());
            session.watch().end(*number);
        }
        return to.map_or(Ok(()), |to| write(&session.finish(0)?, to));
    }
    let to = to.context("say the new file")?;
    let mut session = Session::new(open, &known, Alone);
    names.for_each(|(name, id)| session.name(name, id));
    for (number, step) in &steps {
        session.step(&step.ops).with_context(|| format!("step {number}"))?;
    }
    write(&session.finish(0)?, to)?;
    Ok(())
}
