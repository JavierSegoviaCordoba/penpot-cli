// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! How many answers of each function are the same, and an example of the ones that are not.

use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Equal,
    /// Penpot throws and the engine refuses.
    BothFail,
    /// Penpot answers and the engine refuses.
    Refused,
    /// The same, when what Penpot answers has a number that is not one.
    NotANumber,
    /// Penpot throws and the engine answers.
    NotSeen,
    Different,
}

const KINDS: [(Kind, &str); 6] = [
    (Kind::Equal, "equal"),
    (Kind::BothFail, "both fail"),
    (Kind::Refused, "refused"),
    (Kind::NotANumber, "no number"),
    (Kind::NotSeen, "not seen"),
    (Kind::Different, "different"),
];

#[derive(Default)]
pub struct Counts {
    functions: BTreeMap<String, BTreeMap<Kind, usize>>,
    refused: BTreeMap<String, usize>,
    wrong: bool,
}

impl Counts {
    pub fn add(&mut self, function: &str, kind: Kind, why: String, asked: &str, answer: &str) {
        let count = self.functions.entry(function.to_owned()).or_default().entry(kind).or_default();
        *count += 1;
        match kind {
            Kind::Refused => *self.refused.entry(format!("{function}: {why}")).or_default() += 1,
            Kind::NotSeen | Kind::Different => {
                self.wrong = true;
                if *count == 1 {
                    println!("{function}\n  asked  {asked}\n  Penpot {answer}\n  ours   {why}\n");
                }
            }
            _ => {}
        }
    }

    pub fn right(&self) -> bool {
        !self.wrong && !self.functions.is_empty()
    }

    pub fn print(&self) {
        let row = |name: &str, cells: [String; 6]| println!("{name:32}{}", cells.map(|cell| format!("{cell:>11}")).concat());
        row("", KINDS.map(|(_, name)| name.to_owned()));
        for (function, found) in &self.functions {
            row(function, KINDS.map(|(kind, _)| found.get(&kind).copied().unwrap_or_default().to_string()));
        }
        let all = |kind| self.functions.values().filter_map(|found| found.get(&kind)).sum::<usize>();
        row("all", KINDS.map(|(kind, _)| all(kind).to_string()));
        for (why, count) in &self.refused {
            println!("refused {count} times: {why}");
        }
    }
}
