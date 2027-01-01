// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The outline of a boolean, drawn again from the layers inside of it: `update-bool-shape`.

use std::sync::Arc;

use crate::refused::{Refused, Result};
use crate::value::Shape;

pub fn draw(_boolean: &mut Shape, _children: &[Arc<Shape>]) -> Result<()> {
    Err(Refused::new("a boolean has to be drawn again because something inside changed"))
}
