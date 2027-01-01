// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `penpot-sync-engine <cases> <answers>`: works out every case under a folder and writes its answer in the same place of another one.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use penpot_sync_engine::boolean::{outline, outline_with};
use penpot_sync_engine::case::{read_case, write_answer};
use penpot_sync_engine::cljs::use_numbered_ids;
use penpot_sync_engine::refused::{Refused, Result};
use penpot_sync_engine::sync::{outcome, sync};

fn main() -> ExitCode {
    use_numbered_ids();
    outline_with(outline);
    let paths: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [cases, answers] = paths.as_slice() else {
        eprintln!("say the folder of the cases and the one for the answers");
        return ExitCode::from(2);
    };
    let mut found = Vec::new();
    find(cases, &mut found);
    found.sort();
    let mut refused = 0;
    for folder in &found {
        let name = folder.strip_prefix(cases).unwrap_or(folder);
        if let Err(reason) = answer(folder, &answers.join(name)) {
            refused += 1;
            println!("refused {}: {reason}", name.display());
        }
    }
    println!("{} cases, {refused} refused", found.len());
    ExitCode::from(u8::from(refused > 0 || found.is_empty()))
}

fn find(folder: &Path, found: &mut Vec<PathBuf>) {
    if folder.join("task.json").is_file() {
        found.push(folder.to_owned());
        return;
    }
    let inside = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
    inside.filter(|path| path.is_dir()).for_each(|path| find(&path, found));
}

fn answer(folder: &Path, to: &Path) -> Result<()> {
    let start = Instant::now();
    let case = read_case(folder)?;
    let read = start.elapsed();
    let start = Instant::now();
    let answer = sync(&case.files, &case.task)?;
    let synced = start.elapsed();
    let file = case.files.get(&case.task.file).ok_or_else(|| Refused::new("the file is not there"))?;
    let outcome = outcome(file, &answer.redo, case.now)?;
    if read.as_millis() > 100 {
        println!(
            "{}: read in {read:.2?}, worked out in {synced:.2?}, {} changes",
            folder.display(),
            answer.redo.len()
        );
    }
    write_answer(to, &answer, &outcome)
}
