// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The renderer of Penpot (`render-wasm`), run from Rust without a browser: it lays out boards and measures texts.

pub mod booleans;
pub mod fonts;
pub mod glue;
mod host;
pub mod module;
pub mod page;
pub mod renderer;
pub mod tape;
pub mod usage;
