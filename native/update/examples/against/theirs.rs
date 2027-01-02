// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The file of Penpot after each step, from the commits of its page.

use anyhow::{Context, Result};
use penpot_sync_engine::cljs::{Uuid, use_these_ids};
use penpot_sync_engine::model::{Action, Change, File};
use penpot_sync_engine::transit::{read, write};
use penpot_sync_engine::value::{Pool, Value};
use penpot_update::{Open, Step, Watch};

use crate::differences::{Differences, compare};
use crate::record::{LAYING_OUT, Record};
use crate::timers;

pub struct Theirs {
    file: File,
    record: Record,
    /// Whether every step starts from what Penpot had.
    follow: bool,
}

fn added(changes: &[Change]) -> Vec<Uuid> {
    let ids = changes.iter().filter_map(|change| match &change.action {
        Action::Add { id, .. } => Some(*id),
        _ => None,
    });
    ids.collect()
}

impl Theirs {
    pub fn new(file: File, record: Record, follow: bool) -> Self {
        Self { file, record, follow }
    }
}

impl Watch for Theirs {
    /// The new layers get the ids that they have in Penpot.
    fn changes(&mut self, changes: Vec<Change>) -> Result<Vec<Change>> {
        let pairs: Vec<(String, String)> = added(&changes)
            .into_iter()
            .zip(added(self.record.first()))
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
            self.record.first().len(),
            pairs.len()
        );
        let changes = all.items().unwrap_or_default().iter().map(Change::from_value);
        Ok(changes.collect::<Result<_, _>>()?)
    }

    fn after(&mut self, step: Step, open: &mut Open) -> Result<()> {
        for commit in self.record.of(step, open.pages[open.page].id) {
            self.file.apply(&commit.changes)?;
        }
        let mut all = Differences::default();
        for page in &open.pages {
            let theirs = &self.file.page(page.id).context("a page is not in the file of Penpot")?.objects;
            compare(&page.objects, theirs, &mut all);
        }
        println!("== {step:?}: {all}");
        if let Step::PageOpened(_) = step {
            let id = open.pages[open.page].id;
            let mut next = self.file.clone();
            for commit in self.record.next_of(id, LAYING_OUT) {
                next.apply(&commit.changes)?;
            }
            let theirs = &next.page(id).context("a page is not in the file of Penpot")?.objects;
            timers::find(open, theirs)?;
        }
        if step == Step::TokensLaidOut {
            // The head of a component that is swapped has the id of before.
            let objects = open.now();
            let new = self.record.kept().flat_map(|commit| added(&commit.changes));
            use_these_ids(new.filter(|id| !objects.contains(*id)));
        }
        if self.follow {
            open.replace(self.file.clone(), |_| false)?;
            let objects = open.now().clone();
            open.stage.load(&objects)?;
        }
        Ok(())
    }
}
