// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The outline of a boolean, drawn again from the layers inside of it: `update-bool-shape`.

use crate::boolean::lines;
use crate::model::Objects;
use crate::path::measure;
use crate::refused::Result;
use crate::value::Shape;

pub fn draw(boolean: &mut Shape, objects: &Objects) -> Result<()> {
    let content = lines(boolean, objects)?;
    measure(boolean, content)
}
