// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The file of Penpot after each commit, next to ours.

use std::collections::HashMap;

use anyhow::{Context, Result, bail};
use penpot_edits::{By, Commit, Turn, Watch};
use penpot_sync_engine::cljs::Uuid;
use penpot_sync_engine::model::{Action, ContainerId, File, Objects};
use penpot_update::Open;
use rustc_hash::FxHashSet;

use crate::cells;
use crate::differences::{Differences, compare};
use crate::lines::meant;
use crate::record::{self, Record};

pub struct Theirs {
    file: File,
    record: Record,
    groups: HashMap<u32, Option<Uuid>>,
    pub equal: usize,
    pub different: usize,
    /// When the order was not the usual one.
    pub other_order: usize,
}

const MOST: usize = 12;

fn kind(commit: &record::Commit) -> Option<By> {
    Some(match commit.origin.as_str() {
        "update-shapes-buffer" => By::Tokens,
        "update-shapes" if commit.stacked => By::Boards,
        "update-shapes" => By::Texts,
        "sync-file" => By::Sync,
        "undefined" | "update-page-position-data" => By::Lines,
        _ => return None,
    })
}

fn only(objects: &Objects, ids: &[Uuid]) -> Objects {
    let mut some = Objects::default();
    for id in ids {
        if let Some(layer) = objects.get(*id) {
            some.set(*id, meant(cells::in_order(layer)));
        }
    }
    some
}

impl Theirs {
    pub fn new(file: File, record: Record) -> Self {
        Self {
            file,
            record,
            groups: HashMap::new(),
            equal: 0,
            different: 0,
            other_order: 0,
        }
    }

    pub fn end(&mut self, step: usize) {
        // The next commit says it when this fails.
        self.skip_same_lines().ok();
        if self.record.left(step) > 0 {
            self.skip_nothing().ok();
        }
        println!(
            "   {} commits equal and {} different so far, {} in another order than the usual one, {} of Penpot left",
            self.equal,
            self.different,
            self.other_order,
            self.record.left(step)
        );
    }

    /// The commits of the library itself go before the ones of the layers.
    fn skip_library(&mut self) -> Result<()> {
        while self.record.next().is_some_and(record::Commit::is_of_the_library) {
            if let Some(commit) = self.record.take() {
                commit.apply(&mut self.file)?;
            }
        }
        Ok(())
    }

    /// Whether it writes what its layers have already.
    fn says_nothing(&self, commit: &record::Commit) -> Result<bool> {
        let mut file = self.file.clone();
        let changes = commit.apply(&mut file)?;
        Ok(changes.iter().all(|change| {
            let id = match &change.action {
                Action::Reorder { parent_id, .. } => Some(*parent_id),
                action => action.layer(),
            };
            let layer = |file: &File| match (change.container, id) {
                (ContainerId::Page(page), Some(id)) => file.page(page).and_then(|page| page.objects.get(id).cloned()),
                _ => None,
            };
            layer(&file).is_some() && layer(&file) == layer(&self.file)
        }))
    }

    /// Penpot writes again the order of a grid and the cells that it has, and we do not when its boards are laid out.
    fn skip_nothing(&mut self) -> Result<()> {
        while let Some(commit) = self.record.next().filter(|commit| commit.origin == "update-shapes") {
            if !self.says_nothing(commit)? {
                break;
            }
            self.record.take();
        }
        Ok(())
    }

    /// Penpot writes again the lines of a text that are where they were, and we do not.
    fn skip_same_lines(&mut self) -> Result<()> {
        while self.record.next().and_then(kind) == Some(By::Lines) {
            let commit = self.record.next().context("there is a commit")?;
            if !self.says_nothing(commit)? {
                break;
            }
            self.record.take();
        }
        Ok(())
    }
}

impl Watch for Theirs {
    fn turn(&mut self, waiting: &[Turn]) -> Turn {
        // The next commit says it when this fails.
        self.skip_same_lines().ok();
        let turn_of = |record: &Record| {
            record.next().and_then(|commit| match commit.origin.as_str() {
                "touch-component" => Some(Turn::Components),
                _ => match kind(commit)? {
                    By::Boards if commit.layers() == 1 && waiting.contains(&Turn::Fonts) => Some(Turn::Fonts),
                    By::Boards => Some(Turn::Boards),
                    By::Texts => Some(Turn::Texts),
                    _ => None,
                },
            })
        };
        let mut next = turn_of(&self.record);
        if next.is_none_or(|turn| !waiting.contains(&turn)) {
            self.skip_nothing().ok();
            next = turn_of(&self.record);
        }
        let turn = next.filter(|turn| waiting.contains(turn)).unwrap_or(waiting[0]);
        self.other_order += usize::from(turn != waiting[0]);
        turn
    }

    fn joins_rewritten(&mut self) -> bool {
        let next = self.record.next();
        next.is_none_or(|commit| kind(commit) != Some(By::Texts) || !commit.alone)
    }

    fn committed(&mut self, commit: &Commit, open: &Open) -> Result<()> {
        self.skip_library()?;
        if commit.by != By::Lines {
            self.skip_same_lines()?;
        }
        if !commit.layers.is_empty() {
            self.skip_nothing()?;
        }
        let theirs = self.record.take().context("Penpot has no more commits")?;
        let changes = theirs.apply(&mut self.file)?;
        if kind(&theirs).is_some_and(|by| by != commit.by && !matches!(commit.by, By::Edit | By::Font)) {
            bail!("commit {} of Penpot is {} and ours is {:?}", theirs.number, theirs.origin, commit.by);
        }
        let group = *self.groups.entry(commit.group).or_insert(theirs.group);
        if group != theirs.group {
            println!("   commit {}: another group", theirs.number);
        }
        let mut ids: FxHashSet<(usize, Uuid)> = commit.layers.iter().copied().collect();
        let ours = ids.len();
        let mut count = 0;
        for change in &changes {
            let ContainerId::Page(page) = change.container else { continue };
            let Some(at) = open.pages.iter().position(|leaf| leaf.id == page) else {
                continue;
            };
            if let Action::Modify { id, .. } | Action::Add { id, .. } | Action::Delete { id, .. } = &change.action {
                count += 1;
                ids.insert((at, *id));
            }
        }
        let mut all = Differences::default();
        for (at, page) in open.pages.iter().enumerate() {
            let theirs: &Objects = &self.file.page(page.id).context("a page is not there")?.objects;
            let ids: Vec<Uuid> = ids.iter().filter(|(page, _)| *page == at).map(|(_, id)| *id).collect();
            compare(&only(&page.objects, &ids), &only(theirs, &ids), &mut all);
        }
        if all.is_none() {
            self.equal += 1;
        } else {
            self.different += 1;
            println!(
                "commit {} {:?}: {ours} layers of ours, {count} changes of theirs, {all}",
                theirs.number, commit.by
            );
            if self.different >= MOST {
                bail!("too many differences");
            }
        }
        Ok(())
    }

    fn touched(&mut self, component: Uuid) -> Result<()> {
        let theirs = self.record.take().context("Penpot has no more commits")?;
        theirs.apply(&mut self.file)?;
        if theirs.touched() != Some(component) {
            bail!(
                "commit {} of Penpot is {} {:?} and ours is the component {component}",
                theirs.number,
                theirs.origin,
                theirs.touched()
            );
        }
        Ok(())
    }
}
