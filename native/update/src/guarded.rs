// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Stops an update that would do something that nobody asked for, as the program does before it sends anything.

use anyhow::{Result, bail};
use penpot_checks::design::Design;
use penpot_checks::guard::{Allow, Asked, Reading, Write, refusal};
use penpot_sync_engine::model::{File, Files};

use crate::open::Open;

/// How many things the message has.
const SAID: usize = 5;

/// `library_before`: the library before its own changes, when it had any, to know which sizes come from them.
pub fn guarded(open: &Open, before: &Files, library_before: Option<&File>, allow: &Allow) -> Result<()> {
    let mut now = before.clone();
    now.insert(open.id, File::new(open.value()?)?.into());
    let mut sizes = Reading::new(&now);
    library_before.into_iter().for_each(|library| sizes.add(library));
    sizes.add(&before[&open.id]);
    let write = Write {
        before: &Design::new(before, open.id)?,
        after: &open.design()?,
        asked: &Asked::default(),
        sizes_before: &sizes.end(),
    };
    if let Some(refusal) = refusal(&write, allow) {
        let first = refusal.problems.iter().take(SAID);
        let first: Vec<String> = first.map(|problem| format!("{problem:?}")).collect();
        bail!("{}:\n{}", refusal.why, first.join("\n"));
    }
    Ok(())
}
