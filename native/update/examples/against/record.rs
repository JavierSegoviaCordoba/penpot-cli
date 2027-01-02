// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The commits that the page of Penpot made in an update, and which ones belong to each step of it.

use std::collections::VecDeque;
use std::path::Path;

use anyhow::{Context, Result};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::model::{Change, ContainerId};
use penpot_sync_engine::value::{Pool, Value};
use penpot_update::Step;
use serde::Deserialize;

const SYNC: &str = "event sync-file";
const SWAPPED: &str = "swapped pieces in their place";
pub const LAYING_OUT: &str = "laying out a page again";
const KEPT: [&str; 3] = ["keep", "keep the alignment", "update"];
const FOLLOW: &str = "follow";
const TOKENS: &str = "event propagate-workspace-tokens";

#[derive(Deserialize)]
struct Line {
    part: String,
    origin: String,
}

pub struct Commit {
    part: String,
    origin: String,
    pub changes: Vec<Change>,
}

impl Commit {
    fn is_of(&self, page: Uuid) -> bool {
        let here = |change: &Change| change.container == ContainerId::Page(page);
        self.changes.first().is_some_and(here)
    }
}

/// What a page says of itself is looked at when all ends, in `rest`.
fn is_of_layers(change: &Value) -> bool {
    let kind = change.get(kw::TYPE).as_keyword().map(Keyword::name);
    !matches!(kind, Some("set-guide" | "mod-page"))
}

pub struct Record(VecDeque<Commit>);

impl Record {
    /// `run`: the folder with `commits.json` and `commits.transit`.
    pub fn read(run: &Path) -> Result<Self> {
        let lines: Vec<Line> = serde_json::from_str(&std::fs::read_to_string(run.join("commits.json"))?)?;
        let all = crate::read(&run.join("commits.transit"), &mut Pool::default())?;
        let all = all.items().context("the commits are not a list")?;
        let commits = lines.into_iter().zip(all).map(|(line, commit)| {
            let changes = commit.get(Keyword::new("redo"));
            let changes = changes
                .items()
                .unwrap_or_default()
                .iter()
                .filter(|change| is_of_layers(change))
                .map(Change::from_value);
            Ok(Commit {
                part: line.part,
                origin: line.origin,
                changes: changes.collect::<Result<_, _>>()?,
            })
        });
        // One that only has guides would look like the end of a step.
        let has_layers = |commit: &Result<Commit>| commit.as_ref().map_or(true, |commit| !commit.changes.is_empty());
        Ok(Self(commits.filter(has_layers).collect::<Result<_>>()?))
    }

    pub fn first(&self) -> &[Change] {
        self.0.iter().find(|commit| commit.part == SYNC).map_or(&[], |commit| &commit.changes)
    }

    /// What the next step keeps.
    pub fn kept(&self) -> impl Iterator<Item = &Commit> {
        self.0.iter().take_while(|commit| KEPT.contains(&&*commit.part))
    }

    fn take(&mut self, most: usize, is: impl Fn(&Commit) -> bool) -> Vec<Commit> {
        let until = self.0.iter().take(most).position(|commit| !is(commit));
        self.0.drain(..until.unwrap_or(most.min(self.0.len()))).collect()
    }

    /// The pages do not depend on each other, so the next ones of a page are taken wherever they are.
    fn take_of(&mut self, page: Uuid, part: &str) -> Vec<Commit> {
        let mut taken = Vec::new();
        while let Some(at) = self.0.iter().position(|commit| commit.is_of(page))
            && self.0[at].part == part
        {
            taken.extend(self.0.remove(at));
        }
        taken
    }

    /// The ones that `take_of` would take.
    pub fn next_of(&self, page: Uuid, part: &str) -> impl Iterator<Item = &Commit> {
        let here = self.0.iter().filter(move |commit| commit.is_of(page));
        here.take_while(move |commit| commit.part == part)
    }

    pub fn of(&mut self, step: Step, page: Uuid) -> Vec<Commit> {
        match step {
            Step::Opened => self.take(usize::MAX, |commit| ![SYNC, TOKENS].contains(&&*commit.part)),
            Step::Synced => self.take(1, |_| true),
            Step::LaidOut => self.take(usize::MAX, |commit| commit.part == SYNC),
            Step::Swapped => {
                let last = self.0.iter().rposition(|commit| commit.part == SWAPPED);
                self.take(last.map_or(0, |last| last + 1), |_| true)
            }
            // A file without tokens has no commit of them, and what comes next is of other steps.
            Step::Followed => self.take(usize::MAX, |commit| commit.part == FOLLOW),
            Step::Tokens => self.take(usize::MAX, |commit| {
                commit.part == TOKENS && commit.origin.ends_with("update-shapes-buffer")
            }),
            Step::TokensLaidOut => self.take(usize::MAX, |commit| commit.part == TOKENS),
            Step::Kept => self.take(usize::MAX, |commit| KEPT.contains(&&*commit.part)),
            Step::PageOpened(_) => {
                // When it is laid out again is because some layers followed once more.
                let mut taken = self.take(usize::MAX, |commit| commit.part == FOLLOW);
                taken.extend(self.take_of(page, "opening another page"));
                taken
            }
            Step::PageLaidOut(_) => self.take_of(page, LAYING_OUT),
            Step::Drawings(_) => self.take_of(page, "drawings in their frame"),
            Step::End => self.take(usize::MAX, |_| true),
        }
    }
}
