// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The changes that somebody asks for in a design, one after another, with everything that the page of Penpot does after each one: its layout,
//! its texts, and the copies of the components that changed.

mod arranging;
mod asked;
mod batch;
mod combining;
mod commit;
mod components;
mod copying;
mod dangling;
mod data;
mod deleting;
mod details;
mod drawing;
mod duplicating;
mod flexing;
mod following;
mod giving;
mod gridding;
mod history;
mod joining;
mod kept;
mod lettering;
mod linking;
mod mains;
mod marked;
mod moving;
mod naming;
mod narrowing;
mod noted;
pub mod operation;
mod ordering;
mod painting;
mod pathing;
mod plugin_data;
mod properties;
mod property;
mod relocating;
mod removing;
mod session;
mod setting;
mod settle;
mod sizing;
mod steps;
mod still;
mod svg;
mod text_size;
mod tokens;
mod tracking;
mod updating;
mod variants;
mod watch;
mod writing;

pub use commit::{By, Commit};
pub use session::Session;
pub use watch::{Alone, Turn, Watch};
