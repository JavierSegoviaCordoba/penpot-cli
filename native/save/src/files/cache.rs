// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The files that were downloaded, as `cache.cljs` leaves them: a line in transit that says what it is, and what the server said, word by word, with zstd.
//! A disk that is full, or a folder that cannot be written, is not an error: it is downloaded again the next time.

use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Seek as _, Write as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use anyhow::Result;
use penpot_sync_engine::cljs::{Keyword, Uuid, random_id};
use penpot_sync_engine::transit;
use penpot_sync_engine::value::Value;

use super::kept::Kept;
use super::length::Counted;

const DEFAULT_MB: f64 = 1000.0;
/// Penpot also cleans a file by itself, without a new number for it: what was downloaded longer ago is downloaded again.
pub const MOST_OLD: Duration = Duration::from_hours(24);
/// One that a program was writing when it ended.
const CUT_OLD: Duration = Duration::from_mins(10);
/// Another one when what is written here changes.
pub const FORM: f64 = 1.0;
const LEVEL: i32 = 1;

pub struct Cache {
    folder: PathBuf,
    most: u64,
}

struct There {
    path: PathBuf,
    is_cut: bool,
    bytes: u64,
    used: SystemTime,
}

pub fn now() -> u64 {
    let since = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    since.unwrap_or_default().as_millis() as u64
}

fn length_of(text: &Path) -> Result<u64> {
    let mut counted = Counted::new(File::open(text)?);
    io::copy(&mut counted, &mut io::sink())?;
    Ok(counted.length)
}

impl Cache {
    pub fn from_environment() -> Option<Self> {
        let folder = std::env::var_os("PENPOT_CLI_CACHE").filter(|folder| !folder.is_empty())?;
        let mb = std::env::var("PENPOT_CLI_CACHE_MB")
            .ok()
            .and_then(|mb| mb.trim().parse().ok())
            .unwrap_or(DEFAULT_MB);
        (mb > 0.0).then(|| Self {
            folder: folder.into(),
            most: (mb * 1e6) as u64,
        })
    }

    fn place(&self, id: Uuid) -> PathBuf {
        self.folder.join(format!("{id}.file"))
    }

    pub fn drop(&self, id: Uuid) {
        // Windows does not delete what another program reads.
        let _ = fs::remove_file(self.place(id));
    }

    /// What there is of a file, or `None` if there is nothing or it is too old.
    pub fn look(&self, id: Uuid) -> Option<Kept> {
        let path = self.place(id);
        let file = File::open(&path).ok()?;
        let kept = Kept::open(BufReader::with_capacity(1 << 20, file), &path);
        if kept.is_none() {
            self.drop(id);
        }
        kept
    }

    /// Keeps the text of a file. It is written beside and then takes its name, so that nobody reads a half one.
    pub fn keep(&self, id: Uuid, about: &Value, text: &Path) {
        let new = self.folder.join(format!("{id}.file.{}.{}", std::process::id(), random_id()));
        let kept = self.write(&new, about, text).and_then(|()| Ok(fs::rename(&new, self.place(id))?));
        if kept.is_err() {
            let _ = fs::remove_file(&new);
        }
        self.clean();
    }

    fn write(&self, new: &Path, about: &Value, text: &Path) -> Result<()> {
        fs::create_dir_all(&self.folder)?;
        let head = Value::map([
            (Keyword::new("form"), FORM.into()),
            (Keyword::new("about"), about.clone()),
            (Keyword::new("at"), (now() as f64).into()),
            (Keyword::new("size"), (length_of(text)? as f64).into()),
        ]);
        let mut options = File::options();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut sink = BufWriter::new(options.open(new)?);
        writeln!(sink, "{}", transit::write(&head).map_err(anyhow::Error::msg)?)?;
        let mut from = File::open(text)?;
        let size = from.seek(io::SeekFrom::End(0))?;
        from.rewind()?;
        let mut packed = zstd::Encoder::new(sink, LEVEL)?;
        packed.include_checksum(true)?;
        packed.set_pledged_src_size(Some(size))?;
        io::copy(&mut from.take(size), &mut packed)?;
        packed.finish()?.flush()?;
        Ok(())
    }

    fn there(&self) -> Vec<There> {
        let entries = fs::read_dir(&self.folder).into_iter().flatten().flatten();
        let about = entries.filter_map(|entry| {
            let about = entry.metadata().ok()?;
            Some(There {
                is_cut: !entry.file_name().to_string_lossy().ends_with(".file"),
                path: entry.path(),
                bytes: about.len(),
                used: about.modified().ok()?,
            })
        });
        about.collect()
    }

    /// Leaves only the last ones used that fit, and none of the ones that are too old or that a program was writing when it ended.
    fn clean(&self) {
        let mut there = self.there();
        there.sort_by_key(|file| std::cmp::Reverse(file.used));
        let mut total = 0;
        for file in there {
            let with = if file.is_cut { total } else { total + file.bytes };
            let limit = if file.is_cut { CUT_OLD } else { MOST_OLD };
            if with > self.most || file.used.elapsed().unwrap_or_default() > limit {
                let _ = fs::remove_file(file.path);
            } else {
                total = with;
            }
        }
    }
}
