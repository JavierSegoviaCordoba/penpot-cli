// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The files of Penpot, as transit on the disk.

use std::fs::File as DiskFile;
use std::io::{BufWriter, Write as _};
use std::path::Path;

use anyhow::{Context, Result, anyhow};
use penpot_sync_engine::model::File;
use penpot_sync_engine::transit::{read_from, write_to};
use penpot_sync_engine::value::{Pool, Value};

pub fn read(path: &Path, pool: &mut Pool) -> Result<File> {
    let source = DiskFile::open(path).with_context(|| path.display().to_string())?;
    let value = read_from(source, pool).map_err(|error| anyhow!("{}: {error}", path.display()))?;
    Ok(File::new(value)?)
}

pub fn write(value: &Value, path: &Path) -> Result<()> {
    let mut sink = BufWriter::new(DiskFile::create(path).with_context(|| path.display().to_string())?);
    write_to(value, &mut sink).map_err(|error| anyhow!("{}: {error}", path.display()))?;
    Ok(sink.flush()?)
}
