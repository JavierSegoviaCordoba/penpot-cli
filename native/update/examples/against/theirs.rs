// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The file of Penpot after each step, from the commits of its page.

use anyhow::{Context, Result};
use penpot_sync_engine::cljs::{Keyword, Uuid};
use penpot_sync_engine::model::{Action, Change, File};
use penpot_sync_engine::transit::{read, write};
use penpot_sync_engine::value::{Pool, Value};
use penpot_update::{Open, Step, Watch};

use crate::differences::{Differences, compare};

pub struct Theirs {
    file: File,
    commits: Vec<Vec<Change>>,
    done: usize,
    /// Whether every step starts from what Penpot had.
    follow: bool,
}

/// How many commits Penpot had made when a step ended.
fn commits_until(step: Step) -> Option<usize> {
    Some(match step {
        Step::Opened => 0,
        Step::Synced => 1,
        Step::LaidOut => 6,
        Step::Swapped => 7,
        Step::Tokens => 10,
        Step::TokensLaidOut => 13,
        Step::PageOpened(0) => return None,
        Step::PageLaidOut(0) => 17,
        Step::Drawings(0) => 18,
        Step::PageOpened(1) => 19,
        Step::PageLaidOut(1) => 23,
        Step::Drawings(1) => 24,
        Step::PageOpened(_) => 26,
        Step::PageLaidOut(_) => 30,
        Step::Drawings(_) => 31,
        Step::OwnPlaces => 34,
    })
}

fn added(changes: &[Change]) -> Vec<Uuid> {
    let ids = changes.iter().filter_map(|change| match &change.action {
        Action::Add { id, .. } => Some(*id),
        _ => None,
    });
    ids.collect()
}

impl Theirs {
    pub fn new(file: File, commits: &Value, follow: bool) -> Result<Self> {
        let redo = |commit: &Value| -> Result<Vec<Change>> {
            let changes = commit.get(Keyword::new("redo"));
            Ok(changes
                .items()
                .unwrap_or_default()
                .iter()
                .map(Change::from_value)
                .collect::<Result<_, _>>()?)
        };
        let commits = commits.items().context("the commits are not a list")?;
        Ok(Self {
            file,
            commits: commits.iter().map(redo).collect::<Result<_>>()?,
            done: 0,
            follow,
        })
    }
}

impl Watch for Theirs {
    /// The new layers get the ids that they have in Penpot.
    fn changes(&mut self, changes: Vec<Change>) -> Result<Vec<Change>> {
        let pairs: Vec<(String, String)> = added(&changes)
            .into_iter()
            .zip(added(&self.commits[0]))
            .map(|(our, their)| (our.to_string(), their.to_string()))
            .collect();
        let all = Value::vector(changes.iter().map(Change::to_value).collect());
        let mut text = write(&all).map_err(anyhow::Error::msg)?;
        for (our, their) in &pairs {
            text = text.replace(our, their);
        }
        let all = read(&text, &mut Pool::default()).map_err(anyhow::Error::msg)?;
        println!(
            "{} changes and {} of Penpot, {} new layers",
            changes.len(),
            self.commits[0].len(),
            pairs.len()
        );
        let changes = all.items().unwrap_or_default().iter().map(Change::from_value);
        Ok(changes.collect::<Result<_, _>>()?)
    }

    fn after(&mut self, step: Step, open: &mut Open) -> Result<()> {
        let Some(until) = commits_until(step) else {
            return Ok(());
        };
        for commit in &self.commits[self.done..until] {
            self.file.apply(commit)?;
        }
        self.done = until;
        let mut all = Differences::default();
        for page in &open.pages {
            let theirs = &self.file.page(page.id).context("a page is not in the file of Penpot")?.objects;
            compare(&page.objects, theirs, &mut all);
        }
        println!("== {step:?}: {all}");
        if self.follow {
            open.replace(self.file.clone(), |_| false)?;
            let objects = open.now().clone();
            open.stage.load(&objects)?;
        }
        Ok(())
    }
}
