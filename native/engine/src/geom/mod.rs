// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The geometry of Penpot, with its numbers to the last bit: the same operations in the same order, also where they look redundant.

mod group;
mod matrix;
mod modifiers;
mod moving;
pub mod number;
mod path;
mod point;
mod points;
mod rect;
mod transform;

pub use group::{update_group, update_mask};
pub use modifiers::Modifiers;
pub use moving::move_shape;
pub use path::content_close;
pub use points::points_center;
pub use transform::{apply_transform, apply_transform_rotating};
