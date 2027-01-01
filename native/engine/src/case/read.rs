// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Reads a case. What cannot be understood is refused.

use std::fs::{self, File as DiskFile};
use std::path::Path;
use std::sync::Arc;

use crate::cljs::Uuid;
use crate::model::{File, Files};
use crate::refused::{Refused, Result};
use crate::sync::{Assets, Task};
use crate::transit::read_from;
use crate::value::Pool;

pub struct Case {
    pub task: Task,
    pub now: i64,
    pub files: Files,
}

pub fn read_case(folder: &Path) -> Result<Case> {
    let (task, now) = read_task(&folder.join("task.json"))?;
    let mut paths = vec![folder.join("file.transit")];
    if let Ok(libraries) = fs::read_dir(folder.join("libs")) {
        paths.extend(libraries.flatten().map(|entry| entry.path()));
    }
    let mut pool = Pool::default();
    let mut files = Files::default();
    for path in paths {
        let file = read_file(&path, &mut pool)?;
        files.insert(file.id, Arc::new(file));
    }
    Ok(Case { task, now, files })
}

fn unreadable(path: &Path, error: impl std::fmt::Display) -> Refused {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    Refused::new(format!("{name} cannot be read: {error}"))
}

fn read_file(path: &Path, pool: &mut Pool) -> Result<File> {
    let source = DiskFile::open(path).map_err(|error| unreadable(path, error))?;
    File::new(read_from(source, pool).map_err(|error| unreadable(path, error))?)
}

fn read_task(path: &Path) -> Result<(Task, i64)> {
    let text = fs::read_to_string(path).map_err(|error| unreadable(path, error))?;
    let json: serde_json::Value = serde_json::from_str(&text).map_err(|error| unreadable(path, error))?;
    if json["format"] != 1 {
        return Err(Refused::new("the case is of another format"));
    }
    let id = |key: &str| json[key].as_str().and_then(Uuid::parse);
    let needed = |key: &str| id(key).ok_or_else(|| Refused::new(format!("the task does not say its {key}")));
    let assets = match json["assetType"].as_str() {
        None => None,
        Some("components") => Some(Assets::Components),
        Some("colors") => Some(Assets::Colors),
        Some("typographies") => Some(Assets::Typographies),
        Some(other) => return Err(Refused::new(format!("there are no assets called {other}"))),
    };
    let task = Task {
        file: needed("file")?,
        library: needed("library")?,
        assets,
        asset: id("assetId"),
    };
    Ok((task, json["now"].as_i64().unwrap_or_default()))
}
