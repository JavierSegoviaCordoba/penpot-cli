// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The program: a job in JSON goes in, and its steps and its answer, one line each, come out. All that it does is of the library.

mod answer;
mod download;
mod job;
mod plain;
mod save;
mod shelf;
mod tools;
mod undo;

use std::io::Read as _;
use std::process::ExitCode;

use anyhow::Result;
use serde::de::DeserializeOwned;
use serde_json::json;

const USAGE: &str = "penpot-save save|undo|finish|download <job.json or ->, or --version";

/// It changes when a job or an answer is no longer what it was, so that a program of another build is known before it starts.
const PROTOCOL: u32 = 1;

/// There is no job to do.
#[derive(Debug)]
struct Unusable(String);

impl std::fmt::Display for Unusable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Unusable {}

/// A job with an account inside is refused, as anything that is not known.
fn job<T: DeserializeOwned>(path: Option<&str>) -> Result<T> {
    let text = match path {
        Some("-") => {
            let mut text = String::new();
            std::io::stdin().read_to_string(&mut text)?;
            text
        }
        Some(path) => std::fs::read_to_string(path).map_err(|why| Unusable(format!("{path}: {why}")))?,
        None => "{}".into(),
    };
    // The error says the name of what is wrong and its place, and never what it has.
    let job = serde_json::from_str(&text);
    Ok(job.map_err(|why| Unusable(format!("the job cannot be read: {} at the line {}", kind(&why), why.line())))?)
}

fn kind(error: &serde_json::Error) -> String {
    let said = error.to_string();
    let is_of_names = ["unknown field", "missing field", "duplicate field"]
        .iter()
        .any(|start| said.starts_with(start));
    if is_of_names {
        said.split(", expected")
            .next()
            .unwrap_or_default()
            .split(" at line")
            .next()
            .unwrap_or_default()
            .to_owned()
    } else {
        "it is not as it has to be".into()
    }
}

fn answered() -> Result<serde_json::Value> {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let path = words.get(1).map(String::as_str);
    match words.first().map(String::as_str) {
        Some("--version") => Ok(json!({ "protocol": PROTOCOL })),
        Some("save") => save::save(job(path)?),
        Some("undo") => undo::undo(job(path)?),
        Some("finish") => undo::finish(job(path)?),
        Some("download") => download::download(job(path)?),
        _ => Err(Unusable(USAGE.into()).into()),
    }
}

/// 0 when there is an answer, whatever it says, and 2 when there is none.
pub fn run() -> ExitCode {
    let (answer, code) = match answered() {
        Ok(answer) => (answer, ExitCode::SUCCESS),
        Err(error) if error.is::<Unusable>() => (json!({ "error": error.to_string() }), ExitCode::from(2)),
        Err(error) => (answer::stopped(&error), ExitCode::SUCCESS),
    };
    tools::print(&answer);
    code
}
