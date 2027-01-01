// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The files of Penpot, as transit on the disk.

use std::fs::File as DiskFile;
use std::io::{BufRead as _, BufReader, BufWriter, Write as _};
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

/// Whether two files are the same one, without reading what they say.
pub fn same_bytes(one: &Path, other: &Path) -> Result<bool> {
    let open = |path: &Path| DiskFile::open(path).with_context(|| path.display().to_string());
    let (one, other) = (open(one)?, open(other)?);
    if one.metadata()?.len() != other.metadata()?.len() {
        return Ok(false);
    }
    let (mut one, mut other) = (BufReader::with_capacity(1 << 16, one), BufReader::with_capacity(1 << 16, other));
    loop {
        let (a, b) = (one.fill_buf()?, other.fill_buf()?);
        let size = a.len().min(b.len());
        if a[..size] != b[..size] {
            return Ok(false);
        }
        if size == 0 {
            return Ok(a.len() == b.len());
        }
        one.consume(size);
        other.consume(size);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_files_are_the_same_when_all_their_bytes_are() {
        let folder = std::env::temp_dir().join(format!("penpot-update-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = |name: &str, last: u8| {
            let (path, mut bytes) = (folder.join(name), vec![1; 200_000]);
            bytes.push(last);
            std::fs::write(&path, bytes).unwrap();
            path
        };
        let (one, equal, other) = (file("one", 1), file("equal", 1), file("other", 2));
        assert!(same_bytes(&one, &equal).unwrap());
        assert!(!same_bytes(&one, &other).unwrap());
        std::fs::write(&other, [1]).unwrap();
        assert!(!same_bytes(&one, &other).unwrap());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
