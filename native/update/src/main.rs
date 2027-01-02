// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `penpot-update <job.json>`: takes the changes of a library in some files, without Penpot, and says how long each part took. What a job has is
//! in `penpot_update::job`. `penpot-update --needs <job.json>` only says what has to be brought before.

use std::io::{BufReader, Write as _};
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
use penpot_update::asks_for;
use penpot_update::clock::Clock;
use penpot_update::job::{Job, Wanted};
use penpot_update::queue::Queue;
use penpot_update::room::Room;
use penpot_update::shared::{Done, Shared};
use penpot_update::stopped::{Kind, Stopped};
use penpot_update::version;

fn millis(took: Duration) -> f64 {
    took.as_secs_f64() * 1000.0
}

fn print_clock(clock: &Clock) {
    for (part, took) in &clock.parts {
        println!("{:>10.1} ms  {part}", millis(*took));
    }
}

fn say(name: &Path, done: &Result<Done>, took: Duration) {
    let name = name.display();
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

/// What is done with each file as soon as it ends: a line for a person, or one for the program that sends more files.
fn answer_line(name: &Path, done: &Result<Done>) -> Result<()> {
    let line = answer::line(name, done, usage().peak_resident)?;
    let mut out = std::io::stdout().lock();
    writeln!(out, "{line}")?;
    Ok(out.flush()?)
}

/// How many files were refused.
fn run(path: &str) -> Result<usize> {
    let start = Instant::now();
    let mut clock = Clock::default();
    let shared = Shared::new(Job::read(Path::new(path))?, &mut clock)?;
    let job = shared.job();
    if !job.more {
        print_clock(&clock);
    }

    let queue = Queue::new(job, BufReader::new(std::io::stdin()));
    let room = Room::new(job.room);
    let refused = AtomicUsize::new(0);
    let answers = Mutex::new(vec![Value::Nil; job.files.len()]);
    let in_json = Mutex::new(vec![serde_json::Value::Null; job.files.len()]);
    let wants_json = job.answer.as_ref().is_some_and(|path| path.extension().is_some_and(|end| end == "json"));
    let work = || -> Result<()> {
        while let Some(next) = queue.next() {
            let bytes = |wanted: &Wanted| std::fs::metadata(&wanted.file).map_or(0, |about| about.len() as usize);
            let _place = room.take(next.wanted.as_ref().map_or(0, bytes));
            let start = Instant::now();
            let (name, done) = match next.wanted {
                Ok(wanted) => {
                    let done = update(&shared, &wanted);
                    if wants_json {
                        let answer = answer::json_of_file(&wanted.asked, &done, |why| shared.named(why, &wanted));
                        in_json.lock().expect("the answers")[next.place] = answer;
                    }
                    (wanted.asked, done)
                }
                Err(why) => (next.line.into(), Err(why)),
            };
            refused.fetch_add(usize::from(done.is_err()), Ordering::Relaxed);
            if job.more {
                answer_line(&name, &done)?;
            } else {
                say(&name, &done, start.elapsed());
                if !wants_json {
                    answers.lock().expect("the answers")[next.place] = answer::of_file(&name, &done);
                }
            }
        }
        Ok(())
    };
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..job.at_once.max(1)).map(|_| scope.spawn(work)).collect();
        workers.into_iter().try_for_each(|worker| worker.join().expect("a worker"))
    })?;
    if job.more {
        // Each one was answered on its own.
        return Ok(0);
    }
    let refused = refused.into_inner();
    let peak = usage().peak_resident;
    if let Some(path) = &job.answer {
        if wants_json {
            answer::write_json(path, &in_json.into_inner().expect("the answers"), peak)?;
        } else {
            answer::write(path, &clock, answers.into_inner().expect("the answers"), peak)?;
        }
    }
    println!("{:>10.1} ms  in all, {refused} refused", millis(start.elapsed()));
    println!("{:>10} MB  at most", peak / 1_000_000);
    Ok(refused)
}

/// 0: everything was done, or each file was answered in its line. 1: some file was refused. 2: the job could not be done, and the reason is in the errors.
fn main() -> ExitCode {
    let asked = std::env::args().nth(1);
    if asked.as_deref() == Some("--version") {
        println!("{}", version::line());
        return ExitCode::SUCCESS;
    }
    if asked.as_deref() == Some("--needs") {
        let path = std::env::args().nth(2).context("say the file of the job");
        return match path.and_then(|path| asks_for::of(&Job::read(Path::new(&path))?)) {
            Ok(needs) => {
                println!("{needs}");
                ExitCode::SUCCESS
            }
            Err(why) => {
                eprintln!("{why:#}");
                ExitCode::from(2)
            }
        };
    }
    let path = asked.context("say the file of the job");
    match path.and_then(|path| run(&path)) {
        Ok(refused) => ExitCode::from(u8::from(refused > 0)),
        Err(why) => {
            eprintln!("{why:#}");
            ExitCode::from(2)
        }
    }
}
