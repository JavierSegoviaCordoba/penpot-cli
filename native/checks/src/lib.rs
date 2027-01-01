// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What the program does after Penpot's own sync of a library: it keeps what a copy said, and refuses anything that nobody asked for.
//! Each check is the one of the program in ClojureScript, with the same words.

pub mod design;
pub mod guard;
pub mod keep;
pub mod marks;
pub mod plain;
pub mod same;
pub mod verify;
