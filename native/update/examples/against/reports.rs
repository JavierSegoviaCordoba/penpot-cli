// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The faults that the file ends with, beside the ones that Penpot found.

use std::path::Path;

use anyhow::Result;
use penpot_checks::plain::print;
use penpot_sync_engine::cljs::Keyword;
use penpot_sync_engine::value::{Pool, Value};
use penpot_update::Open;
use penpot_update::faults::{Said, Verify};
use serde::Deserialize;

#[derive(Deserialize)]
struct Task {
    verify: Option<Said>,
}

pub fn compare(open: &Open, run: &Path) -> Result<()> {
    let task: Task = serde_json::from_str(&std::fs::read_to_string(run.join("task.json"))?)?;
    let Some(said) = task.verify else { return Ok(()) };
    let ours = open.faults(&Verify::new(&said)?)?.to_value();
    let answer = crate::read(&run.join("answer.transit"), &mut Pool::default())?;
    let theirs = answer.get(Keyword::new("faults"));
    for name in ["copies", "layers", "content"].map(Keyword::new) {
        if ours.get(name) != theirs.get(name) {
            println!("{}: ours {}, theirs {}", name.name(), print(&ours.get(name)), print(&theirs.get(name)));
        }
    }
    let list = |report: &Value| report.get(Keyword::new("faults")).items().unwrap_or_default().to_vec();
    let (ours, theirs) = (list(&ours), list(&theirs));
    let more = ours.iter().filter(|fault| !theirs.contains(fault)).map(|fault| ("only ours", fault));
    let less = theirs.iter().filter(|fault| !ours.contains(fault)).map(|fault| ("only theirs", fault));
    more.chain(less).take(6).for_each(|(whose, fault)| println!("{whose}: {}", print(fault)));
    println!(
        "== faults: {} and {} of Penpot, {}",
        ours.len(),
        theirs.len(),
        if ours == theirs { "equal" } else { "DIFFERENT" }
    );
    Ok(())
}
