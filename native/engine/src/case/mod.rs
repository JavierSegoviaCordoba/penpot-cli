// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A case of `native/oracle/FORMAT.md` on disk: what is asked, and the answer of the engine.

mod read;
mod write;

pub use read::{Case, read_case};
pub use write::write_answer;
