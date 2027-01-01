// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The files of a job, one by one for whoever is free: the ones that it says, and then one for each line that comes while it works.

use std::io::BufRead;
use std::sync::{Mutex, PoisonError};

use anyhow::Result;

use crate::job::{Job, Wanted};

pub struct Queue<'a, R> {
    job: &'a Job,
    state: Mutex<State<R>>,
}

struct State<R> {
    next: usize,
    /// Nothing when no more files come.
    lines: Option<R>,
}

/// A file, with its place in the job.
pub struct Next {
    pub place: usize,
    pub wanted: Result<Wanted>,
    /// What was asked, when it cannot be read.
    pub line: String,
}

impl<'a, R: BufRead> Queue<'a, R> {
    pub fn new(job: &'a Job, lines: R) -> Self {
        let lines = job.more.then_some(lines);
        let state = Mutex::new(State { next: 0, lines });
        Self { job, state }
    }

    /// Waits until there is one. Nothing when all of them are taken and no more come.
    pub fn next(&self) -> Option<Next> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let place = state.next;
        let (wanted, line) = match self.job.files.get(place) {
            Some(wanted) => (Ok(wanted.clone()), String::new()),
            None => {
                let line = next_line(state.lines.as_mut()?)?;
                (
                    line.as_ref().map_or_else(|why| Err(anyhow::anyhow!("{why}")), |line| self.job.more(line)),
                    line.unwrap_or_default(),
                )
            }
        };
        if wanted.is_err() && line.is_empty() {
            // The input is broken, and it would be for ever.
            state.lines = None;
        }
        state.next += 1;
        Some(Next { place, wanted, line })
    }
}

/// The next line that says something.
fn next_line(lines: &mut impl BufRead) -> Option<std::io::Result<String>> {
    lines
        .lines()
        .map(|line| line.map(|line| line.trim().to_owned()))
        .find(|line| !line.as_ref().is_ok_and(String::is_empty))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn job(more: bool) -> Job {
        let job = format!(r#"{{"library": "l", "fonts": "f", "renderer": "r", "more": {more}, "files": [{{"file": "one"}}]}}"#);
        Job::parse(&job, Path::new("folder")).unwrap()
    }

    fn all(job: &Job, lines: &str) -> Vec<Option<String>> {
        let queue = Queue::new(job, lines.as_bytes());
        let name = |next: Next| next.wanted.ok().map(|wanted| wanted.file.display().to_string().replace('\\', "/"));
        std::iter::from_fn(|| queue.next()).map(name).collect()
    }

    #[test]
    fn the_lines_come_after_the_ones_of_the_job_and_an_odd_one_does_not_end_it() {
        let lines = "{\"file\": \"two\"}\n\nodd\n{\"file\": \"three\", \"to\": \"there\"}\n";
        let found = all(&job(true), lines);
        let expected = [Some("folder/one"), Some("folder/two"), None, Some("folder/three")];
        assert_eq!(found, expected.map(|name| name.map(str::to_owned)));
    }

    #[test]
    fn without_more_nobody_reads_the_input() {
        assert_eq!(all(&job(false), "{\"file\": \"two\"}"), [Some("folder/one".to_owned())]);
    }
}
