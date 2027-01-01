// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Writes the answer as the recorder does: `actual.transit`, `after.transit` and `frames.transit`.

use std::fs::{self, File as DiskFile};
use std::io::{BufWriter, Write};
use std::path::Path;

use crate::cljs::kw;
use crate::refused::{Refused, Result};
use crate::sync::{Answer, Outcome};
use crate::transit::write_to;
use crate::value::Value;

pub fn write_answer(folder: &Path, answer: &Answer, outcome: &Outcome) -> Result<()> {
    fs::create_dir_all(folder).map_err(unwritable)?;
    let changes = Value::map([
        (
            kw::REDO_CHANGES,
            Value::vector(answer.redo.iter().map(|change| change.to_value()).collect()),
        ),
        (
            kw::UNDO_CHANGES,
            Value::vector(answer.undo.iter().map(|change| change.to_value()).collect()),
        ),
    ]);
    let pair = |(page, frame): &(_, _)| Value::vector(vec![Value::Uuid(*page), Value::Uuid(*frame)]);
    write(&folder.join("actual.transit"), &changes)?;
    write(&folder.join("after.transit"), &outcome.data)?;
    write(&folder.join("frames.transit"), &Value::vector(outcome.frames.iter().map(pair).collect()))
}

fn unwritable(error: impl std::fmt::Display) -> Refused {
    Refused::new(format!("the answer cannot be written: {error}"))
}

fn write(path: &Path, value: &Value) -> Result<()> {
    let mut sink = BufWriter::new(DiskFile::create(path).map_err(unwritable)?);
    write_to(value, &mut sink).map_err(unwritable)?;
    sink.flush().map_err(unwritable)
}
