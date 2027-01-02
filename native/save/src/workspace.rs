// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A folder of this program for what waits on the disk until it is sent, beside the ones of `disk.cljs`. It goes away with the program, and the ones of a program
//! that died are taken away by the next one.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use anyhow::{Context, Result};

use crate::alive::is_alive;

pub struct Workspace {
    folder: PathBuf,
    next: AtomicU32,
}

/// Another one in the same program has another number.
static OPENED: AtomicU32 = AtomicU32::new(0);

fn clean(above: &Path) {
    for entry in fs::read_dir(above).into_iter().flatten().flatten() {
        let pid = entry.file_name().to_str().and_then(|name| name.parse().ok());
        if pid.is_some_and(|pid| !is_alive(pid)) {
            // Somebody else may be taking it away too.
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

impl Workspace {
    pub fn open() -> Result<Self> {
        Self::open_in(&std::env::temp_dir().join("penpot-cli"))
    }

    pub fn open_in(above: &Path) -> Result<Self> {
        fs::create_dir_all(above).with_context(|| above.display().to_string())?;
        clean(above);
        let number = OPENED.fetch_add(1, Ordering::Relaxed);
        let folder = above.join(std::process::id().to_string()).join(format!("save-{number}"));
        fs::create_dir_all(&folder).with_context(|| folder.display().to_string())?;
        Ok(Self {
            folder,
            next: AtomicU32::new(0),
        })
    }

    /// A path that nobody has.
    pub fn fresh(&self, word: &str) -> PathBuf {
        let number = self.next.fetch_add(1, Ordering::Relaxed);
        self.folder.join(format!("{word}.{number}"))
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
        if let Some(own) = self.folder.parent() {
            // Only when it is empty: the program that uses this one may have things of its own there.
            let _ = fs::remove_dir(own);
        }
    }
}
