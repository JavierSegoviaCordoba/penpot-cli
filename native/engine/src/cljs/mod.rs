// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What ClojureScript does by itself and the answer of Penpot depends on: hashes, the order of its maps, keywords, ids, numbers.

pub mod hash;
pub mod js;
mod keyword;
mod new_ids;
mod random;
mod time_ids;
mod uuid;

pub use keyword::{Keyword, kw};
pub use new_ids::{forget_these_ids, keep_these_ids_from_cells, next_cell_id, next_id, random_id, use_numbered_ids, use_these_ids};
pub use uuid::Uuid;
