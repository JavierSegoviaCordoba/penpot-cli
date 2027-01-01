// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `penpot-update <job.json>`: takes the changes of a library in some files, without Penpot, and says how long each part took. What a job has is
//! in `penpot_update::job`.

use std::path::Path;
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use penpot_renderer::usage::usage;
use penpot_update::clock::Clock;
use penpot_update::job::{Job, Wanted};
use penpot_update::shared::{Done, Shared};

fn millis(took: Duration) -> f64 {
    took.as_secs_f64() * 1000.0
}

fn print_clock(clock: &Clock) {
    for (part, took) in &clock.parts {
        println!("{:>10.1} ms  {part}", millis(*took));
    }
}

/// Whether it was done.
fn say(wanted: &Wanted, done: &Result<Done>, took: Duration) -> bool {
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
    done.is_ok()
}

fn main() -> Result<ExitCode> {
    let start = Instant::now();
    let path = std::env::args().nth(1).context("say the file of the job")?;
    let mut clock = Clock::default();
    let shared = Shared::new(Job::read(Path::new(&path))?, &mut clock)?;
    print_clock(&clock);

    let (next, refused) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let work = || {
        while let Some(wanted) = shared.job().files.get(next.fetch_add(1, Ordering::Relaxed)) {
            let start = Instant::now();
            let done = shared.update(wanted);
            if !say(wanted, &done, start.elapsed()) {
                refused.fetch_add(1, Ordering::Relaxed);
            }
        }
    };
    std::thread::scope(|scope| {
        for _ in 0..shared.job().at_once.max(1) {
            scope.spawn(work);
        }
    });
    let refused = refused.into_inner();
    println!("{:>10.1} ms  in all, {refused} refused", millis(start.elapsed()));
    println!("{:>10} MB  at most", usage().peak_resident / 1_000_000);
    Ok(ExitCode::from(u8::from(refused > 0)))
}
