// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The jobs, as they are written in JSON.

use std::collections::BTreeMap;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use penpot_checks::guard::{Allow, Asked, Kind};
use penpot_sync_engine::cljs::Uuid;
use serde::Deserialize;
use serde_json::{Map, Value as Json};

use crate::ending::State;
use crate::write::{About, ReadAs, Taken};

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Save {
    /// For the name of the save points. Without it, it is a small change.
    pub what: Option<String>,
    /// Only looks.
    pub dry: bool,
    /// What the guard lets by, anywhere.
    pub allow: Vec<String>,
    /// What the history keeps of it. Its `id`, its `name` and its `undoes` are the ones of the write.
    pub record: Map<String, Json>,
    /// In the order in which they are written: a library before the files that use it.
    pub files: Vec<SaveFile>,
    /// Files in transit that the others use, by their id. One that is not here is downloaded.
    pub libraries: BTreeMap<String, PathBuf>,
    /// The connections of the program that asks, that are nobody.
    pub ours: Vec<String>,
    pub taken: Vec<TakenJob>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveFile {
    pub id: String,
    /// The file as it was read, in transit. Without it, it is downloaded.
    pub before: Option<PathBuf>,
    /// A list of changes in transit.
    pub changes: Option<PathBuf>,
    /// Or the whole file as it has to be.
    pub after: Option<PathBuf>,
    /// What is done on purpose: the kinds of the guard, by layer.
    #[serde(default)]
    pub asked: BTreeMap<String, Vec<String>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TakenJob {
    pub file: String,
    pub library: String,
    /// The number and the project of the library that was read: one that changed after is not marked.
    pub revn: Option<u64>,
    pub project: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Undo {
    pub job: Option<String>,
    pub dry: bool,
    pub marks: Map<String, Json>,
    pub record: Map<String, Json>,
    pub ours: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Finish {
    pub ours: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Download {
    pub files: Vec<String>,
    /// A folder where each one is left as `<id>.transit`. Without it they only go to the copies that are kept.
    pub to: Option<PathBuf>,
    /// The ones that are going to be written, with their names: if somebody has one open, nothing is downloaded.
    #[serde(default)]
    pub free: BTreeMap<String, String>,
    /// The connections of the program that asks, that are nobody.
    #[serde(default)]
    pub ours: Vec<String>,
}

pub fn id(text: &str) -> Result<Uuid> {
    Uuid::parse(text).with_context(|| format!("\"{text}\" is not an id"))
}

pub fn ids(texts: &[String]) -> Result<Vec<Uuid>> {
    texts.iter().map(|text| id(text)).collect()
}

pub fn about(mut record: Map<String, Json>) -> About {
    let mut take = |name: &str| record.remove(name).and_then(|value| value.as_str().map(str::to_owned));
    About {
        name: take("name"),
        id: take("id"),
        undoes: take("undoes"),
        more: {
            // They are of the write itself.
            for own in ["state", "at", "why", "files", "undone", "seconds"] {
                record.remove(own);
            }
            record
        },
    }
}

impl Save {
    pub fn allow(&self) -> Result<Allow> {
        let mut allow = Allow::default();
        let bad: Vec<_> = self.allow.iter().filter(|word| allow.add(word).is_none()).collect();
        if !bad.is_empty() {
            return Err(State::NothingWritten.stop(format!("--allow does not know {bad:?}")));
        }
        Ok(allow)
    }

    pub fn taken(&self) -> Result<Vec<Taken>> {
        let taken = |taken: &TakenJob| {
            Ok(Taken {
                file: id(&taken.file)?,
                library: id(&taken.library)?,
                read: match (&taken.project, taken.revn) {
                    (Some(project), Some(revn)) => Some(ReadAs { project: id(project)?, revn }),
                    _ => None,
                },
            })
        };
        self.taken.iter().map(taken).collect()
    }
}

impl SaveFile {
    pub fn asked(&self) -> Result<Asked> {
        let mut asked = Asked::default();
        for (layer, kinds) in &self.asked {
            for kind in kinds {
                let Some(kind) = Kind::of(kind) else {
                    bail!("the guard does not know \"{kind}\"")
                };
                asked.add(id(layer)?, kind);
            }
        }
        Ok(asked)
    }
}
