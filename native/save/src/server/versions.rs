// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The versions of a file, and how one is put back without losing what somebody saves at the same moment.

use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::value::Value;

use super::Server;

#[derive(Clone, Debug)]
pub struct Version {
    pub id: Uuid,
    /// The number that the file had.
    pub revn: u64,
    /// The copy that Penpot makes by itself before it puts another one back.
    is_copy: bool,
}

/// How the file was before a version was put over it.
#[derive(Clone, Copy, Debug)]
pub struct Numbers {
    pub revn: u64,
    pub vern: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Put {
    /// The server did not put it, now.
    Not,
    Done,
    /// This many saves came just before, and would have gone: the file is as the last of them left it.
    Saved(u64),
}

const AGAIN: Duration = Duration::from_secs(2);
const TRIES: usize = 10;

fn version(said: &Value) -> Option<Version> {
    let text = |name| said.get(Keyword::new(name));
    Some(Version {
        id: said.get(kw::ID).as_uuid()?,
        revn: text("revn").as_number()? as u64,
        // The other ones that it makes are of a save.
        is_copy: text("created-by").as_text() == Some("system") && !text("label").as_text().is_some_and(|label| label.starts_with("internal/")),
    })
}

impl Server {
    /// The last one first.
    pub fn versions(&self, file: Uuid) -> Result<Vec<Version>> {
        let said = self.patient(|| self.rpc("get-file-snapshots", [("file-id", file.into())]))?;
        let said = said.items().context("the server does not give the versions of a file")?;
        Ok(said.iter().filter_map(version).collect())
    }

    pub fn make_version(&self, file: Uuid, label: &str) -> Result<Uuid> {
        let said = self.rpc("create-file-snapshot", [("file-id", file.into()), ("label", label.into())])?;
        said.get(kw::ID).as_uuid().context("the server does not give a version of before")
    }

    pub fn drop_version(&self, file: Uuid, version: Uuid) {
        // One that stays is only one more in the list.
        let _ = self.rpc("delete-file-snapshot", [("file-id", file.into()), ("id", version.into())]);
    }

    fn numbers(&self, project: Uuid, file: Uuid) -> Result<Numbers> {
        let row = self.patient(|| self.row(project, file))?.context("the file is not there any more")?;
        Ok(Numbers {
            revn: row.revn(),
            vern: row.vern(),
        })
    }

    /// Asks for it once. Gives the copy that Penpot made just before, or `None` when it did not put the version.
    fn put_once(&self, (project, file): (Uuid, Uuid), version: Uuid, vern: u64) -> Result<Option<Version>> {
        let known = self.versions(file)?;
        // What it says is of no use: the file is looked at after it.
        let _ = self.rpc("restore-file-snapshot", [("file-id", file.into()), ("id", version.into())]);
        if self.numbers(project, file)?.vern == vern {
            return Ok(None);
        }
        let mut copies = self.versions(file)?.into_iter().filter(|one| one.is_copy);
        let copy = copies.find(|one| known.iter().all(|known| known.id != one.id));
        copy.map(Some)
            .context("its version of before is back, and the server does not say whether somebody had saved the file just before")
    }

    /// Puts a version over the file, that was `before`. Penpot first makes a copy of the file as it is then, whatever it has, and refuses only what is saved
    /// after that copy. So a save that came between our last look and its copy would be lost, and only the number of the copy says it: then the copy is put back.
    pub fn put_version(&self, file: (Uuid, Uuid), version: Uuid, before: Numbers) -> Result<Put> {
        let Some(copy) = self.put_once(file, version, before.vern)? else {
            return Ok(Put::Not);
        };
        if copy.revn <= before.revn {
            return Ok(Put::Done);
        }
        let lost = |why: &str| {
            anyhow!(
                "somebody saved the file at the same moment, and {why}: what the first one did is in the version {}",
                copy.id
            )
        };
        for _ in 0..TRIES {
            let now = self.numbers(file.0, file.1)?;
            if now.revn != copy.revn + 1 {
                bail!(lost("again after it"));
            }
            match self.put_once(file, copy.id, now.vern).map_err(|error| lost(&format!("{error:#}")))? {
                Some(second) if second.revn == now.revn => return Ok(Put::Saved(copy.revn - before.revn)),
                // That one was before its own copy too, and is only in it.
                Some(second) => bail!(lost(&format!("again after it, which is in the version {}", second.id))),
                None => self.clock.sleep(AGAIN),
            }
        }
        bail!(lost("the server does not put it back"))
    }
}
