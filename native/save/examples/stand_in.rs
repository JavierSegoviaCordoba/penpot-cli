// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The small Penpot of the proofs as a program, to measure a save with big files: `stand_in <file.transit>...` says its address and lasts until its input ends.

#[expect(dead_code, reason = "the proofs use the rest")]
#[path = "../tests/saving/penpot/mod.rs"]
mod penpot;

use std::io::Read as _;

fn main() -> anyhow::Result<()> {
    let files = std::env::args().skip(1).map(|path| penpot_save::files::read(path.as_ref()));
    let penpot = penpot::Penpot::start(files.collect::<anyhow::Result<Vec<_>>>()?);
    println!("{}", penpot.url());
    std::io::stdin().read_to_end(&mut Vec::new())?;
    let world = penpot.world();
    eprintln!("{} saves", world.saves.len());
    Ok(())
}
