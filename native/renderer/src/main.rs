// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Plays tapes of Node in the renderer and says whether the answers are the same, with the time and the memory.
//!
//! penpot-renderer <build/native/renderer> <tape>...

use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

use anyhow::{Context, Result};
use penpot_renderer::module::Code;
use penpot_renderer::renderer::Renderer;
use penpot_renderer::{tape, usage::usage};

fn main() -> Result<ExitCode> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [folder, tapes @ ..] = &arguments[..] else {
        eprintln!("penpot-renderer <folder of the renderer> <tape>...");
        return Ok(ExitCode::from(2));
    };
    let (folder, start) = (Path::new(folder), Instant::now());
    let code = Code::open(folder, &folder.join("compiled"))?;
    println!("code open in {:.1} ms", start.elapsed().as_secs_f64() * 1000.0);
    let mut same = true;
    for name in tapes {
        let steps = tape::read(BufReader::new(File::open(name).with_context(|| format!("opening {name}"))?))?;
        let (before, start) = (usage(), Instant::now());
        let mut renderer = Renderer::start(&code)?;
        let started = start.elapsed();
        let played = tape::play(&mut renderer, &steps)?;
        let after = usage();
        println!(
            "{name}: {} calls in {:.1} ms (started in {:.1} ms); {} answers, {} bytes, {} different, {} in another order; memory: {} MiB in use (+{}), {} MiB asked (+{}), {} MiB of the renderer",
            played.calls,
            played.time.as_secs_f64() * 1000.0,
            started.as_secs_f64() * 1000.0,
            played.answers,
            played.bytes,
            played.different.len(),
            played.other_order,
            mib(after.resident),
            mib(after.resident.saturating_sub(before.resident)),
            mib(after.committed),
            mib(after.committed.saturating_sub(before.committed)),
            mib(renderer.memory_size()),
        );
        for one in played.different.iter().take(20) {
            println!("  different: {one}");
        }
        same &= played.different.is_empty();
    }
    Ok(if same { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

fn mib(bytes: usize) -> usize {
    bytes.div_ceil(1 << 20)
}
