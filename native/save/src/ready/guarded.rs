// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The guard, over a file as it was and as it would be.

use anyhow::Result;
use penpot_checks::design::Design;
use penpot_checks::guard::{Allow, Asked, Problem, Reading, Write, problems};
use penpot_sync_engine::model::{File, Files};

use crate::state::State;

pub struct Guard<'a> {
    /// The libraries that the same save changes, before it, to know which sizes come from them.
    pub libraries_before: &'a [File],
    /// What is done on purpose.
    pub asked: &'a Asked,
    /// What may happen anywhere.
    pub allow: &'a Allow,
}

impl Guard<'_> {
    pub(super) fn problems(&self, files: &Files, before: &File, after: &State) -> Result<Vec<Problem>> {
        let mut now = files.clone();
        now.insert(before.id, File::new(after.to_value())?.into());
        let mut sizes = Reading::new(&now);
        self.libraries_before.iter().for_each(|library| sizes.add(library));
        sizes.add(before);
        let found = problems(&Write {
            before: &Design::new(files, before.id)?,
            after: &Design::new(&now, before.id)?,
            asked: self.asked,
            sizes_before: &sizes.end(),
        });
        Ok(found.into_iter().filter(|problem| !self.allow.allows(problem)).collect())
    }
}
