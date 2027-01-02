// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The changes that somebody asks for in a design, one after another, with everything that the page of Penpot does after each one: its layout,
//! its texts, and the copies of the components that changed.

mod arranging;
mod asked;
mod commit;
mod components;
mod copying;
mod dangling;
mod drawing;
mod flexing;
mod following;
mod giving;
mod history;
mod kept;
mod lettering;
mod marked;
mod moving;
mod noted;
pub mod operation;
mod ordering;
mod painting;
mod properties;
mod relocating;
mod removing;
mod session;
mod setting;
mod settle;
mod sizing;
mod steps;
mod still;
mod text_size;
mod tokens;
mod untied;
mod updating;
mod variants;
mod watch;
mod writing;

pub use commit::{By, Commit};
pub use session::Session;
pub use watch::{Alone, Turn, Watch};
