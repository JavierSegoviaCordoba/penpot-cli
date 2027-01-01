// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A file as the engine works with it: its pages and components, the layers of each one, and the changes that are made to them.

mod change;
mod change_read;
mod change_write;
mod copies;
mod file;
mod objects;
pub mod tree;

pub use change::{Action, Change, ContainerId, Operation};
pub use file::{Component, Container, File, Files};
pub use objects::Objects;
