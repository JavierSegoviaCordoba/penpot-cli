// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The changes that somebody asks for in a design, one after another, with everything that the page of Penpot does after each one: its layout,
//! its texts, and the copies of the components that changed.

mod commit;
mod components;
mod dangling;
mod following;
mod giving;
mod history;
mod lettering;
mod noted;
pub mod operation;
mod ordering;
mod properties;
mod removing;
mod session;
mod settle;
mod steps;
mod text_size;
mod tokens;
mod variants;
mod watch;
mod writing;

pub use commit::{By, Commit};
pub use session::Session;
pub use watch::{Alone, Turn, Watch};
