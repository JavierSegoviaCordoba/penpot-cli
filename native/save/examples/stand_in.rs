// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The small Penpot of the proofs as a program, to measure a save with big files: `stand_in <file.transit>...` says its address and lasts until its input
//! ends. Each line of the input asks which files are now as they began, to the last decimal.

#[expect(dead_code, reason = "the proofs use the rest")]
#[path = "../tests/saving/penpot/mod.rs"]
mod penpot;

use std::io::BufRead as _;

use penpot_save::delta::Delta;
use penpot_save::state::State;

fn main() -> anyhow::Result<()> {
    let files = std::env::args().skip(1).map(|path| penpot_save::files::read(path.as_ref()));
    let penpot = penpot::Penpot::start(files.collect::<anyhow::Result<Vec<_>>>()?);
    println!("{}", penpot.url());
    for line in std::io::stdin().lock().lines() {
        line?;
        for path in std::env::args().skip(1) {
            let began = State::read(&penpot_save::files::read(path.as_ref())?)?;
            let now = State::read(&penpot.world().files[&began.id()?].value())?;
            let is_same = Delta::between(&began, &now).is_exact();
            println!("{}: {}", began.name(), if is_same { "as it began" } else { "another" });
        }
        println!("end");
    }
    let world = penpot.world();
    eprintln!("{} saves", world.saves.len());
    Ok(())
}
