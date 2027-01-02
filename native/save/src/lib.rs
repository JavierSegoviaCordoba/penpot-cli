// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Saves the changes of some Penpot files as one thing: all of them, read back and equal, or none.

mod ahead;
pub mod alive;
mod caught;
pub mod delta;
pub mod ending;
pub mod expected;
pub mod files;
pub mod fingerprint;
pub mod history;
mod hooks;
pub mod message;
mod parts;
mod presence;
pub mod program;
pub mod ready;
pub mod same;
pub mod server;
pub mod state;
pub mod undo;
pub mod workspace;
pub mod write;
