// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What the program says to the one that started it: what was done with each file, also with the ones that were refused, in transit.

use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, Result, anyhow};
use penpot_checks::verify::{Fault, Report};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::transit;
use penpot_sync_engine::value::{Map, Value};
use serde_json::{Value as Json, json};

use crate::clock::Clock;
use crate::disk;
use crate::json::plain;
use crate::shared::Done;
use crate::stopped::{Kind, Stopped};
use crate::update::Asked;

fn entry(name: &str, value: impl Into<Value>) -> (Keyword, Value) {
    (Keyword::new(name), value.into())
}

/// `[name milliseconds]` of each part.
fn parts(clock: &Clock) -> Value {
    let one = |(part, took): &(&'static str, std::time::Duration)| Value::vector(vec![(*part).into(), (took.as_secs_f64() * 1000.0).into()]);
    Value::vector(clock.parts.iter().map(one).collect())
}

/// `file`: as the job says it.
/// {layer [kind]}, the kinds as the guard names them.
fn asked(asked: &Asked) -> Value {
    let all = [("layers", &asked.carried), ("text-style", &asked.aligned), ("tokens", &asked.followed)];
    let kinds = |layer: &Uuid| {
        let kinds = all
            .iter()
            .filter(|(_, layers)| layers.contains(layer))
            .map(|(kind, _)| Keyword::new(kind).into());
        (Value::from(*layer), Value::vector(kinds.collect()))
    };
    let all: Map = all.iter().flat_map(|(_, layers)| layers.iter()).map(kinds).collect();
    Value::Map(all.into())
}

/// What tells a fault from the others, [layer kind attribute] of each one.
fn had(report: &Report) -> Value {
    let one = |fault: &Fault| {
        let fault = fault.to_value();
        Value::vector([kw::ID, Keyword::new("kind"), kw::ATTR].map(|key| fault.get(key)).to_vec())
    };
    Value::vector(report.faults.iter().map(one).collect())
}

pub fn of_file(file: &Path, done: &Result<Done>) -> Value {
    let mut entries = vec![entry("file", file.to_string_lossy().as_ref())];
    match done {
        Ok(done) => {
            entries.push(entry("parts", parts(&done.clock)));
            entries.push(entry("asked", asked(&done.asked)));
            entries.push(entry("given-back", done.given_back as f64));
            entries.extend(done.report.as_ref().map(|report| entry("report", report.to_value())));
            entries.extend(done.had.as_ref().map(|report| entry("had", had(report))));
        }
        Err(error) => {
            let stopped = error.chain().find_map(|cause| cause.downcast_ref::<Stopped>());
            let problems = stopped.map_or(&[][..], |stopped| &stopped.problems);
            let problems = problems.iter().map(|problem| problem.to_value()).collect();
            entries.push(entry("refused", format!("{error:#}").as_str()));
            entries.push(entry("kind", Keyword::new(Kind::of(error).name())));
            entries.push(entry("problems", Value::vector(problems)));
        }
    }
    Value::map(entries)
}

/// The line of a file in a job that gets more of them: what was done, and the most memory that the program had until then, in bytes.
pub fn line(file: &Path, done: &Result<Done>, peak: usize) -> Result<String> {
    let mut answer = of_file(file, done);
    if let Value::Map(answer) = &mut answer {
        let (key, peak) = peak_mb(peak);
        Arc::make_mut(answer).set(key, peak);
    }
    transit::write(&answer).map_err(|why| anyhow!("writing an answer: {why}"))
}

fn peak_mb(peak: usize) -> (Keyword, Value) {
    entry("peak-mb", (peak / 1_000_000) as f64)
}

/// `peak`: in bytes.
pub fn write(path: &Path, shared: &Clock, files: Vec<Value>, peak: usize) -> Result<()> {
    let answer = Value::map([entry("parts", parts(shared)), peak_mb(peak), entry("files", Value::vector(files))]);
    disk::write(&answer, path).context("writing the answer")
}

/// The same in JSON, that says more: see `json_of_file`.
pub fn write_json(path: &Path, files: &[Json], peak: usize) -> Result<()> {
    let answer = json!({ "peak-mb": peak / 1_000_000, "files": files });
    std::fs::write(path, answer.to_string()).context("writing the answer")
}

/// With the changes, and with the names of what a reason says by its id.
pub fn json_of_file(file: &Path, done: &Result<Done>, named: impl Fn(&str) -> String) -> Json {
    let mut answer = plain(&of_file(file, done));
    match done {
        Ok(done) => {
            answer["changes"] = json!(done.changes);
            answer["summary"] = json!(done.summary);
        }
        Err(why) => answer["refused"] = json!(named(&format!("{why:#}"))),
    }
    answer
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_is_refused_is_one_line_with_its_reason() {
        let done = Err(Stopped::unsupported("two\nlines"));
        let line = line(Path::new("a/file.transit"), &done, 12_345_678).unwrap();
        assert!(!line.contains('\n'));
        for part in ["a/file.transit", "two\\nlines", "unsupported", r#""~:peak-mb",12"#] {
            assert!(line.contains(part), "{line}");
        }
    }
}
