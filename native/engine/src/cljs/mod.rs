// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What ClojureScript does by itself and the answer of Penpot depends on: hashes, the order of its maps, keywords, ids, numbers.

pub mod hash;
pub mod js;
mod keyword;
mod uuid;

pub use keyword::{Keyword, kw};
pub use uuid::Uuid;
