// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The grids of `app.common.types.shape.layout`.

mod assign;
mod cells;
mod merge;
mod tracks;

pub use assign::assign;
pub use cells::{Area, Cells};
pub use merge::{merge, remap};
