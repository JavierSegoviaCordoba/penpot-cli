// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! One copy of the disk.

use std::fs::File;
use std::io::{BufRead as _, BufReader};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use penpot_sync_engine::cljs::Keyword;
use penpot_sync_engine::transit;
use penpot_sync_engine::value::{Pool, Value};

use super::cache::{FORM, MOST_OLD, now};
use super::length::Counted;

pub struct Kept {
    head: Value,
    about: Value,
    source: BufReader<File>,
    path: PathBuf,
}

fn number(head: &Value, name: &str) -> Option<f64> {
    head.get(Keyword::new(name)).as_number()
}

impl Kept {
    /// `None` when it is of another form, or too old.
    pub fn open(mut source: BufReader<File>, path: &Path) -> Option<Self> {
        let mut line = String::new();
        source.read_line(&mut line).ok()?;
        let head = transit::read(&line, &mut Pool::default()).ok()?;
        let old = now().checked_sub(number(&head, "at")? as u64)?;
        let is_good = number(&head, "form")? == FORM && u128::from(old) <= MOST_OLD.as_millis();
        is_good.then(|| Self {
            about: head.get(Keyword::new("about")),
            head,
            source,
            path: path.to_owned(),
        })
    }

    pub fn about(&self) -> &Value {
        &self.about
    }

    /// `None` when it is damaged.
    pub fn read(self) -> Option<Value> {
        let text = zstd::Decoder::with_buffer(self.source).ok()?;
        let mut counted = Counted::new(text);
        let value = transit::read_from(BufReader::with_capacity(1 << 20, &mut counted), &mut Pool::default()).ok()?;
        if counted.length as f64 != number(&self.head, "size")? {
            return None;
        }
        // The last one used is the last one that goes.
        let used = File::options().write(true).open(&self.path);
        let _ = used.and_then(|file| file.set_modified(SystemTime::now()));
        Some(value)
    }
}
