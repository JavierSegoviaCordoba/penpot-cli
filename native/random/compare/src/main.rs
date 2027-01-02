// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Asks the engine what Penpot was asked, and says how many answers are the same. `penpot-random-compare <cases>...`, see ../../README.md.
//! It ends with an error if one is different.

mod applied;
mod assets;
mod boolean;
mod cells;
mod counts;
mod geometry;
mod layout;
mod lines;
mod same;
mod shrink;
mod texts;

use std::process::ExitCode;

use counts::{Counts, Kind};
use penpot_sync_engine::refused::Result;
use penpot_sync_engine::transit::read;
use penpot_sync_engine::value::{Pool, Value};
use rayon::prelude::*;

/// What a function of the engine is asked with. `None` when it is not one of the group.
type Answer = Option<Result<Value>>;

fn ask(function: &str, args: &[Value]) -> Result<Value> {
    let answer = texts::ask(function, args)
        .or_else(|| applied::ask(function, args))
        .or_else(|| assets::ask(function, args))
        .or_else(|| geometry::ask(function, args))
        .or_else(|| boolean::ask(function, args))
        .or_else(|| cells::ask(function, args))
        .or_else(|| layout::ask(function, args))
        .or_else(|| lines::ask(function, args));
    answer.unwrap_or_else(|| panic!("nobody answers to {function}"))
}

fn plain(line: &str) -> Value {
    read(line, &mut Pool::default()).unwrap_or_else(|error| panic!("{error}: {line}"))
}

/// Whether what Penpot answers leaves a layer without a place: a number that is not one, or no size at all.
fn breaks(answer: &str) -> bool {
    answer.contains("~zNaN") || answer.contains(&format!("[{}]", ["null"; 8].join(",")))
}

/// The function, what happens and why.
fn compare(asked: &str, answer: &str) -> (String, Kind, String) {
    let asked = plain(asked);
    let [function, args, grown] = asked.items().expect("a question") else {
        panic!("a question has three things")
    };
    let args = args.items().expect("arguments").iter();
    let args: Vec<Value> = args.map(|arg| if grown.truthy() { shrink::shrink(arg) } else { arg.clone() }).collect();
    let function = function.as_text().expect("a name").to_owned();
    let (kind, why) = match (answer.strip_prefix("threw "), ask(&function, &args)) {
        (Some(_), Err(refused)) => (Kind::BothFail, refused.0),
        (Some(error), Ok(_)) => (Kind::NotSeen, error.to_owned()),
        (None, Err(refused)) if breaks(answer) => (Kind::NotANumber, refused.0),
        (None, Err(refused)) => (Kind::Refused, refused.0),
        (None, Ok(ours)) if same::same(&ours, &plain(answer)) => (Kind::Equal, String::new()),
        (None, Ok(ours)) => (Kind::Different, format!("{ours:?}")),
    };
    (function, kind, why)
}

fn main() -> ExitCode {
    boolean::start();
    let mut counts = Counts::default();
    for path in std::env::args().skip(1) {
        let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}"));
        let lines: Vec<&str> = text.lines().collect();
        let (pairs, _) = lines.as_chunks::<2>();
        let results: Vec<_> = pairs.par_iter().map(|[asked, answer]| compare(asked, answer)).collect();
        for ([asked, answer], (function, kind, why)) in pairs.iter().zip(results) {
            counts.add(&function, kind, why, asked, answer);
        }
    }
    counts.print();
    if counts.right() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
