// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A tape: every call that a program in Node made to the renderer, with the bytes that it gave and the answer that it got.
//! `node/recorder.mjs` writes it. Playing it here makes the same calls, and every answer has to be the same, bit by bit.

use std::io::BufRead;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use serde::Deserialize;

use crate::renderer::Renderer;

#[derive(Debug, Deserialize)]
pub struct Step {
    pub call: String,
    #[serde(default)]
    pub numbers: Vec<f64>,
    /// What was written in the memory for this call, in hexadecimal.
    #[serde(default, deserialize_with = "hexadecimal")]
    pub given: Option<Vec<u8>>,
    #[serde(default)]
    pub answer: Option<Answer>,
}

#[derive(Debug, Deserialize)]
pub enum Answer {
    #[serde(rename = "number")]
    Number(f64),
    /// The bytes at the place that it answered.
    #[serde(rename = "bytes", deserialize_with = "bytes")]
    Bytes(Vec<u8>),
    /// How many there are and then the layers that moved, 40 bytes each. In Node they come in another order each time.
    #[serde(rename = "moved", deserialize_with = "bytes")]
    Moved(Vec<u8>),
    /// The call fails.
    #[serde(rename = "failure")]
    Failure(String),
}

const MOVED_SIZE: usize = 40;

/// What came out of a tape.
#[derive(Debug, Default)]
pub struct Played {
    pub calls: usize,
    /// Answers that were compared, and their bytes.
    pub answers: usize,
    pub bytes: usize,
    pub different: Vec<String>,
    /// Calls to lay out whose answer is the same with its layers in another order.
    pub other_order: usize,
    pub time: Duration,
}

/// One step in each line.
pub fn read(lines: impl BufRead) -> Result<Vec<Step>> {
    lines
        .lines()
        .enumerate()
        .map(|(i, line)| serde_json::from_str(&line?).with_context(|| format!("line {} of the tape", i + 1)))
        .collect()
}

pub fn play(renderer: &mut Renderer, steps: &[Step]) -> Result<Played> {
    let (mut played, start) = (Played::default(), Instant::now());
    for (i, step) in steps.iter().enumerate() {
        if let Some(bytes) = &step.given {
            renderer.give(bytes)?;
        }
        played.calls += 1;
        let called = renderer.call(&step.call, &step.numbers).with_context(|| format!("step {}", i + 1));
        let Some(answer) = &step.answer else {
            called?;
            continue;
        };
        let (same, size) = match answer {
            Answer::Failure(_) => (called.is_err(), 0),
            Answer::Number(expected) => (expected.to_bits() == called?.to_bits(), 4),
            Answer::Bytes(expected) => (renderer.read(called?, expected.len())? == expected, expected.len()),
            Answer::Moved(expected) => {
                let got = renderer.read(called?, expected.len())?;
                let exact = got == expected;
                let same = exact || in_order(got) == in_order(expected);
                played.other_order += usize::from(same && !exact);
                (same, expected.len())
            }
        };
        played.answers += 1;
        played.bytes += size;
        if !same {
            played.different.push(format!("step {}, {}", i + 1, step.call));
        }
    }
    played.time = start.elapsed();
    Ok(played)
}

fn in_order(moved: &[u8]) -> (&[u8], Vec<&[u8]>) {
    let (count, layers) = moved.split_at(4);
    let mut layers: Vec<_> = layers.chunks(MOVED_SIZE).collect();
    layers.sort_unstable();
    (count, layers)
}

fn from_hexadecimal(text: &str) -> Result<Vec<u8>> {
    if !text.len().is_multiple_of(2) || !text.is_ascii() {
        bail!("not hexadecimal");
    }
    Ok((0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16))
        .collect::<Result<_, _>>()?)
}

fn bytes<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Vec<u8>, D::Error> {
    from_hexadecimal(&String::deserialize(from)?).map_err(serde::de::Error::custom)
}

fn hexadecimal<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Option<Vec<u8>>, D::Error> {
    bytes(from).map(Some)
}
