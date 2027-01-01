// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Reads files, says what they take in memory, writes each one and reads it again to see that it is the same.
//! `cargo run --release --example roundtrip -- <folder for what is written> <file>...`

#[path = "../tests/support/counting.rs"]
mod counting;

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::time::Instant;

use penpot_sync_engine::transit::{read_from, write_to};
use penpot_sync_engine::value::{Pool, Value};

#[global_allocator]
static COUNTING: counting::Counting = counting::Counting;

fn mb(bytes: usize) -> f64 {
    bytes as f64 / 1_048_576.0
}

fn open(path: &Path, pool: &mut Pool) -> Result<Value, String> {
    read_from(File::open(path).map_err(|error| error.to_string())?, pool)
}

fn main() -> Result<(), String> {
    let mut paths = std::env::args().skip(1);
    let folder = paths.next().ok_or("say the folder for what is written")?;
    let paths: Vec<String> = paths.collect();
    let mut pool = Pool::default();
    let mut files = Vec::new();
    for path in &paths {
        let start = Instant::now();
        files.push(open(Path::new(path), &mut pool)?);
        println!(
            "read in {:.2?}, {:.1} MB with the pool, peak {:.1} MB",
            start.elapsed(),
            mb(counting::now()),
            mb(counting::peak())
        );
    }
    drop(pool);
    println!("{:.1} MB without the pool", mb(counting::now()));
    for (path, file) in paths.iter().zip(&files) {
        let start = Instant::now();
        let written = Path::new(&folder).join(Path::new(path).file_name().ok_or("a path with no name")?);
        let mut sink = BufWriter::new(File::create(&written).map_err(|error| error.to_string())?);
        write_to(file, &mut sink)?;
        sink.flush().map_err(|error| error.to_string())?;
        println!("written in {:.2?}, peak {:.1} MB", start.elapsed(), mb(counting::peak()));
        let again = open(&written, &mut Pool::default())?;
        println!(
            "{}",
            if again == *file {
                "the same after reading it again"
            } else {
                "NOT the same after reading it again"
            }
        );
    }
    Ok(())
}
