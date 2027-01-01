// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What a step did that nobody asked for: then the step is not done, and this is why.

use super::{Allow, Problem, Write, problems};

/// How many are counted, and how many of them are said.
const COUNTED: usize = 400;
const SAID: usize = 200;

#[derive(Clone, Debug)]
pub struct Refusal {
    pub why: String,
    pub problems: Vec<Problem>,
}

/// Nil when nothing happened but what was asked for or is allowed by its name.
pub fn refusal(write: &Write, allow: &Allow) -> Option<Refusal> {
    let mut found: Vec<_> = problems(write)
        .into_iter()
        .filter(|problem| !allow.allows(problem))
        .take(COUNTED)
        .collect();
    let why = format!("it would do {} things that nobody asked for", found.len());
    found.truncate(SAID);
    (!found.is_empty()).then_some(Refusal { why, problems: found })
}
