// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The lines that a text like `M0 0h10v10z` says: `parse` of common/src/app/common/svg/path/parser.js.

mod arc;
mod commands;
mod lines;

use anyhow::{Result, ensure};
use penpot_sync_engine::path::Segment;

/// The lines, all of them from the corner of the page, and only straight ones and curves.
pub fn lines(text: &str) -> Result<Vec<Segment>> {
    let lines = lines::simplified(&commands::read(text)?)?;
    ensure!(!lines.is_empty(), "d has no lines");
    Ok(lines)
}
