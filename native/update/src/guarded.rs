// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Stops an update that would do something that nobody asked for, as the program does before it sends anything.

use anyhow::Result;
use penpot_checks::design::Design;
use penpot_checks::guard::{Allow, Asked, Reading, Write, problems};
use penpot_sync_engine::model::{File, Files};

use crate::open::Open;
use crate::stopped::{Kind, Stopped};

/// `library_before`: the library before its own changes, when it had any, to know which sizes come from them.
pub fn guarded(open: &Open, before: &Files, library_before: Option<&File>, allow: &Allow) -> Result<()> {
    let mut now = before.clone();
    now.insert(open.id, File::new(open.value()?)?.into());
    let mut sizes = Reading::new(&now);
    library_before.into_iter().for_each(|library| sizes.add(library));
    sizes.add(&before[&open.id]);
    let found = problems(&Write {
        before: &Design::new(before, open.id)?,
        after: &open.design()?,
        asked: &Asked::default(),
        sizes_before: &sizes.end(),
    });
    let problems: Vec<_> = found.into_iter().filter(|problem| !allow.allows(problem)).collect();
    if problems.is_empty() {
        return Ok(());
    }
    let why = format!("it would do {} things that nobody asked for", problems.len());
    let kind = Kind::Guard;
    Err(Stopped { kind, why, problems }.into())
}
