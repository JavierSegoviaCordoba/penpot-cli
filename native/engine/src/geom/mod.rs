// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The geometry of Penpot, with its numbers to the last bit: the same operations in the same order, also where they look redundant.

mod bounds;
mod constraints;
mod cube_root;
mod group;
mod matrix;
mod modifiers;
mod moving;
pub mod number;
mod path;
mod plain_path;
mod point;
mod points;
mod rect;
mod transform;
mod tree;
mod trigonometry;

pub use bounds::{Bounds, axis_aligned, bounds_of, height, in_parent, own_points, transform_bounds, width};
pub use constraints::{child_modifiers, constraint_or_default};
pub use cube_root::cube_root;
pub use group::{update_group, update_mask};
pub use modifiers::{Modifiers, Resize};
pub use moving::{move_shape, set_points};
pub use path::{content_close, move_content, path_as_written, path_data, path_numbers, path_segment, transform_content};
pub use plain_path::{Written, write as write_plain_path};
pub use point::intersect;
pub use points::{points_center, transform_points};
pub use transform::{apply_transform, apply_transform_rotating, selrect_of, transform_of};
pub use tree::{Tree, add_modifiers, follow_tree, set_children_modifiers};
pub use trigonometry::{direction, radians, sine_cosine};
