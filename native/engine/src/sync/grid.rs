// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The cells of a grid in a copy: `update-grid-copy-attrs`.

use super::builder::Changes;
use crate::model::{Component, File};
use crate::refused::{Refused, Result};
use crate::value::Shape;

pub fn update_cells(_changes: &mut Changes, _copy: &Shape, _main: &Shape, _file: &File, _component: &Component) -> Result<()> {
    Err(Refused::new("a copy has a grid, and its cells are not worked out"))
}
