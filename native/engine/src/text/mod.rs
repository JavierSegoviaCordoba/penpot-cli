// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `app.common.types.text`: the content of a text, a tree of maps with a root, sets of paragraphs, paragraphs and pieces of text.

mod attributes;
mod difference;
mod equal;
mod parse_float;
mod structure;
mod tree;

pub use attributes::{copy_attrs_keys, copy_text_keys, equal_attrs, get_first_paragraph_text_attrs};
pub use difference::{get_diff_attrs, get_diff_type};
pub use equal::equal;
pub use structure::equal_structure;
pub(crate) use tree::look;
pub use tree::{node_seq, transform_nodes};
