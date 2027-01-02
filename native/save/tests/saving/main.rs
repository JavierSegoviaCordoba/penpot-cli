// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Whole saves against a small Penpot of our own. Nothing waits for real: the time of the program goes a thousand times faster.

mod bench;
mod broken_program;
mod penpot;
mod sample;

mod cut_saves;
mod downloads;
mod failed_saves;
mod marks;
mod open_files;
mod parted_saves;
mod plain_saves;
mod somebody_else;
mod undoing;
