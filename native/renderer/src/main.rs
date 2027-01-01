// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Plays tapes of Node in the renderer and says whether the answers are the same, with the time and the memory.
//!
//! penpot-renderer compile <render-wasm.wasm> <render-wasm.js> <compiled>
//! penpot-renderer play <compiled> <render-wasm.js> <tape>...

use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

use anyhow::{Context, Result};
use penpot_renderer::module::Code;
use penpot_renderer::renderer::Renderer;
use penpot_renderer::{tape, usage::usage};

const USE: &str = "penpot-renderer compile <wasm> <javascript> <compiled> | play <compiled> <javascript> <tape>...";

fn main() -> Result<ExitCode> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match arguments.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["compile", wasm, javascript, compiled] => compile(wasm.as_ref(), javascript.as_ref(), compiled.as_ref()),
        ["play", compiled, javascript, ref tapes @ ..] if !tapes.is_empty() => play(compiled.as_ref(), javascript.as_ref(), tapes),
        _ => {
            eprintln!("{USE}");
            Ok(ExitCode::from(2))
        }
    }
}

fn compile(wasm: &Path, javascript: &Path, compiled: &Path) -> Result<ExitCode> {
    let start = Instant::now();
    Code::compile(wasm, javascript)?.save(compiled)?;
    println!(
        "compiled in {:.1} s, {} MiB, peak {} MiB",
        start.elapsed().as_secs_f64(),
        mib(compiled.metadata()?.len() as usize),
        mib(usage().peak_resident)
    );
    Ok(ExitCode::SUCCESS)
}

fn play(compiled: &Path, javascript: &Path, tapes: &[&str]) -> Result<ExitCode> {
    let start = Instant::now();
    // SAFETY: who calls this says that the file comes from `compile`.
    let code = unsafe { Code::load(compiled, javascript)? };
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
