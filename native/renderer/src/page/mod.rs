// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A page of a file in the renderer: its texts measured and its boards laid out.

mod attributes;
mod batch;
mod boolean;
mod bytes;
mod clean;
mod codes;
mod grid;
mod laying_out;
mod order;
mod path;
mod positions;
mod stage;
pub(crate) mod text;

pub use clean::clean_layer;
pub use laying_out::{First, Page, lay_out_boards, lay_out_page, resize_texts};
pub use stage::{Ask, Rounding, Stage};
