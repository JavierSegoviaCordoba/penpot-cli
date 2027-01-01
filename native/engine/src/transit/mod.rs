// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Transit in JSON, as `app.common.transit` of Penpot reads and writes it.

mod base64;
mod cache;
mod opening;
mod read;
mod read_tags;
mod read_text;
mod write;
mod write_cache;

pub use read::{read, read_from};
pub use write::{write, write_to};

/// The layers of a page as a server keeps them: each one is a text, that is transit by itself.
const OBJECTS_MAP: &str = "penpot/objects-map/v2";
