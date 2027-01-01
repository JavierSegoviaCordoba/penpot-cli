// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Each thing that is looked at, one in each file.

mod come;
mod components;
mod gone;
mod hidden;
mod links;
mod names;
mod no_size;
mod order;
mod outside;
mod own_size;
mod scale;
mod texts;
mod tokens;
mod words_gone;

use super::Problem;
use super::pair::{Both, Pair};

/// The layers that go or come.
pub fn of_the_tree(both: &Both) -> Vec<Problem> {
    let mut found = gone::problems(both);
    found.extend(come::problems(both));
    found.extend(words_gone::problems(both));
    found
}

type Rule = fn(&Pair) -> Option<Problem>;

/// What is looked at in a layer that is there before and after, in the order in which it is said.
pub const OF_A_LAYER: [Rule; 12] = [
    texts::problem,
    components::problem,
    names::problem,
    hidden::problem,
    tokens::problem,
    tokens::problem_of_a_copy,
    links::problem,
    order::problem,
    no_size::problem,
    scale::problem,
    own_size::problem,
    outside::problem,
];
