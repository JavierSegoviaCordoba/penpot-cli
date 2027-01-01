// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `penpot-update <job.json>`: takes the changes of a library in some files, without Penpot, and says how long each part took. What a job has is
//! in `penpot_update::job`.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::process::ExitCode;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use penpot_renderer::usage::usage;
use penpot_sync_engine::value::Value;
use penpot_update::answer;
use penpot_update::clock::Clock;
use penpot_update::job::{Job, Wanted};
use penpot_update::shared::{Done, Shared};
use penpot_update::stopped::{Kind, Stopped};

fn millis(took: Duration) -> f64 {
    took.as_secs_f64() * 1000.0
}

fn print_clock(clock: &Clock) {
    for (part, took) in &clock.parts {
        println!("{:>10.1} ms  {part}", millis(*took));
    }
}

fn say(wanted: &Wanted, done: &Result<Done>, took: Duration) {
    let name = wanted.file.display();
    match done {
        Ok(done) => {
            let faults = done
                .report
                .as_ref()
                .map_or("not looked at".to_owned(), |report| report.faults.len().to_string());
            println!(
                "{name}: done in {:.1} ms, {} layers get numbers back, faults: {faults}",
                millis(took),
                done.given_back
            );
            print_clock(&done.clock);
        }
        Err(why) => println!("{name}: REFUSED in {:.1} ms, {why:#}", millis(took)),
    }
}

/// A fault of the program in a file is not one of the others.
fn update(shared: &Shared, wanted: &Wanted) -> Result<Done> {
    let done = catch_unwind(AssertUnwindSafe(|| shared.update(wanted)));
    done.unwrap_or_else(|_| {
        Err(Stopped::error(
            Kind::Broken,
            "the program failed with this file; the reason is in what it printed",
        ))
    })
}

/// How many files were refused.
fn run(path: &str) -> Result<usize> {
    let start = Instant::now();
    let mut clock = Clock::default();
    let shared = Shared::new(Job::read(Path::new(path))?, &mut clock)?;
    print_clock(&clock);

    let files = &shared.job().files;
    let (next, refused) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let answers = Mutex::new(vec![Value::Nil; files.len()]);
    let work = || {
        loop {
            let place = next.fetch_add(1, Ordering::Relaxed);
            let Some(wanted) = files.get(place) else { break };
            let start = Instant::now();
            let done = update(&shared, wanted);
            say(wanted, &done, start.elapsed());
            refused.fetch_add(usize::from(done.is_err()), Ordering::Relaxed);
            answers.lock().expect("the answers")[place] = answer::of_file(&wanted.asked, &done);
        }
    };
    std::thread::scope(|scope| {
        for _ in 0..shared.job().at_once.max(1) {
            scope.spawn(work);
        }
    });
    let refused = refused.into_inner();
    let peak = usage().peak_resident;
    if let Some(path) = &shared.job().answer {
        answer::write(path, &clock, answers.into_inner().expect("the answers"), peak)?;
    }
    println!("{:>10.1} ms  in all, {refused} refused", millis(start.elapsed()));
    println!("{:>10} MB  at most", peak / 1_000_000);
    Ok(refused)
}

/// 0: everything was done. 1: some file was refused. 2: the job could not be done, and the reason is in the errors.
fn main() -> ExitCode {
    let path = std::env::args().nth(1).context("say the file of the job");
    match path.and_then(|path| run(&path)) {
        Ok(refused) => ExitCode::from(u8::from(refused > 0)),
        Err(why) => {
            eprintln!("{why:#}");
            ExitCode::from(2)
        }
    }
}
