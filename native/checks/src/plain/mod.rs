// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Small things of a layer and of a value that every check uses.

mod layer;
mod letters;
mod maps;
mod print;
mod slot;
mod tidy;

pub use layer::{HEIGHT, WIDTH, frame_side, has_token, is_frame, is_text, near, selrect, side, sizing, token, tokens, turned, unseen};
pub use letters::{base_name, letters, nodes, paragraphs};
pub use maps::{key_order, maps_of, pick, select};
pub use print::{brief, number, print, text};
pub use slot::swap_slot;
pub use tidy::{blank, tidy};
