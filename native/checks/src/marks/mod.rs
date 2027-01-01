// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What a design says that is free: the marks `@own` in the names of its layers, and the rules that are kept apart of it.

mod expression;
mod own;
mod rules;

pub use own::{Marks, chosen, is_free, left_as_it_is};
pub use rules::{OwnRule, Rules};
