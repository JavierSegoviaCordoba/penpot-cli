// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `penpot-tokens values <cases.json> <answers.json>`: compares the values of the tokens with the ones of Penpot.
//! `penpot-tokens expressions <answers.json>`: the same with the numbers of expressions.

use std::process::ExitCode;

use penpot_tokens::check::{Report, expressions, values};

fn run(given: &[String]) -> Result<Report, String> {
    let read = |path: &str| std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"));
    match given.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["values", cases, answers] => values::compare(&read(cases)?, &read(answers)?).map_err(|why| why.0),
        ["expressions", answers] => expressions::compare(&read(answers)?).map_err(|why| why.0),
        _ => Err("penpot-tokens values <cases.json> <answers.json> | expressions <answers.json>".into()),
    }
}

fn main() -> ExitCode {
    match run(&std::env::args().skip(1).collect::<Vec<_>>()) {
        Ok(report) => {
            report.refused.iter().for_each(|line| println!("REFUSED {line}"));
            report.different.iter().for_each(|line| println!("DIFFERENT {line}"));
            println!(
                "{} equal, {} with another error, {} different, {} refused",
                report.equal,
                report.other_errors,
                report.different.len(),
                report.refused.len()
            );
            if report.different.is_empty() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}
