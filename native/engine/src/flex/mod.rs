// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The layout of the layers inside of a piece that follows its parent: what `set-objects-modifiers` of `app.common.geom.modifiers` does
//! after the constraints.

use crate::cljs::Uuid;
use crate::geom::Tree;
use crate::model::Objects;
use crate::refused::{Refused, Result};

/// `objects` has only the piece and what is inside of it. `tree` comes with the constraints already in it.
pub fn lay_out(_tree: &mut Tree, _objects: &Objects, _piece: Uuid) -> Result<()> {
    Err(Refused::new(
        "a swapped piece with a layout inside follows its parent, and its layout is not worked out",
    ))
}
