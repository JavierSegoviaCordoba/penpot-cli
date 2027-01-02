// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Only for the proofs: `PENPOT_CLI_TEST=what:n,what:n` breaks the n-th file of a write, and with `.i` its i-th part. They are the ones of `write.cljs`,
//! and `hurry`, with which nothing waits for real.

use std::path::Path;
use std::time::Duration;

use rustc_hash::FxHashSet;

#[derive(Clone, Debug, Default)]
pub struct Hooks(FxHashSet<String>);

const DEAD: i32 = 9;

impl Hooks {
    pub fn from_environment() -> Self {
        let said = std::env::var("PENPOT_CLI_TEST").unwrap_or_default();
        Self(said.split(',').filter(|hook| !hook.is_empty()).map(str::to_owned).collect())
    }

    pub fn is_hurried(&self) -> bool {
        self.0.contains("hurry")
    }

    pub fn is_quick(&self) -> bool {
        self.0.contains("quick")
    }

    pub fn has(&self, what: &str, place: impl std::fmt::Display) -> bool {
        !self.0.is_empty() && self.0.contains(&format!("{what}:{place}"))
    }

    /// The program ends here, as when somebody kills it.
    pub fn die(&self, what: &str, place: impl std::fmt::Display) {
        if self.has(what, place) {
            std::process::exit(DEAD);
        }
    }

    /// A fault of the program itself.
    pub fn break_down(&self, what: &str, place: impl std::fmt::Display) {
        assert!(!self.has(what, place), "it was asked to break");
    }

    /// The program ends while the server works.
    pub fn die_soon(&self, what: &str, place: impl std::fmt::Display) {
        if self.has(what, place) {
            std::thread::spawn(|| {
                std::thread::sleep(Duration::from_millis(15));
                std::process::exit(DEAD)
            });
        }
    }

    /// Until there is a file `go` in the folder, or half a minute goes by.
    pub fn wait(&self, what: &str, place: impl std::fmt::Display) {
        let tries = if self.has(what, place) { 300 } else { 0 };
        for _ in 0..tries {
            if Path::new("go").exists() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}
