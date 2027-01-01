// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The order in which ClojureScript walks what Penpot groups: as it came up to 8 things, by the hash of them above that.

mod attributes;
mod hash;

pub use attributes::Attributes;
pub use hash::{of_keywords, of_value};

/// A map or a set with more things than this is a tree of hashes.
pub const SMALL: usize = 8;
