// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The changes in lists that are small enough, in the order in which they are sent.

use std::io::Write;

use anyhow::Result;
use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::transit;
use penpot_sync_engine::value::Value;
use rustc_hash::FxHashMap;

use super::groups::Groups;
use super::places::{Place, places};
use super::sections::{Section, sections};
use crate::state::State;

/// Nothing has more layers one inside of another.
const DEEPEST: usize = 40;

/// What is not cut, with its bytes.
struct Unit {
    changes: Vec<Value>,
    size: u64,
}

#[derive(Default)]
struct Count(u64);

impl Write for Count {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0 += bytes.len() as u64;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Unit {
    fn new(changes: Vec<Value>) -> Result<Self> {
        let mut count = Count::default();
        let list = Value::vector(changes);
        transit::write_to(&list, &mut count).map_err(anyhow::Error::msg)?;
        let changes = list.items().unwrap_or_default().to_vec();
        Ok(Self { changes, size: count.0 })
    }
}

/// Every page and every board by its place, before and after.
struct Order {
    pages: FxHashMap<Uuid, usize>,
    boards: FxHashMap<(Uuid, Uuid), usize>,
}

impl Order {
    fn of(before: &State, after: &State) -> Self {
        let (mut pages, mut boards) = (FxHashMap::default(), FxHashMap::default());
        for page in [before, after].iter().flat_map(|state| state.data(kw::PAGES).items().unwrap_or_default()) {
            let next = pages.len();
            pages.entry(page.as_uuid().unwrap_or(Uuid::ZERO)).or_insert(next);
        }
        for page in [after, before].iter().flat_map(|state| state.pages()) {
            let root = page.layers.get(Uuid::ZERO);
            for board in root.iter().flat_map(|root| root.children()) {
                let next = boards.len();
                boards.entry((page.id, *board)).or_insert(next);
            }
        }
        Self { pages, boards }
    }

    fn page(&self, page: Uuid) -> usize {
        self.pages.get(&page).copied().unwrap_or(usize::MAX - 1)
    }

    /// The units of a page in the order of its boards, and the page itself after them.
    fn at(&self, place: Place) -> (usize, usize) {
        match place {
            Place::First => (0, 0),
            Place::Board(page, board) => (self.page(page) + 1, self.boards.get(&(page, board)).copied().unwrap_or(usize::MAX - 1)),
            Place::Page(page) => (self.page(page) + 1, usize::MAX),
            Place::File => (usize::MAX, 0),
        }
    }
}

/// The changes by what belongs together, in the order in which they come.
fn grouped<K: Copy + Eq + std::hash::Hash>(changes: &[Value], of: impl Fn(&Value) -> Vec<K>) -> (Groups<K>, Vec<(K, Vec<Value>)>) {
    let places: Vec<_> = changes.iter().map(of).collect();
    let groups = Groups::of(&places);
    let mut at = FxHashMap::default();
    let mut all: Vec<(K, Vec<Value>)> = Vec::new();
    for (change, places) in changes.iter().zip(&places) {
        let root = groups.root(places[0]);
        let at = *at.entry(root).or_insert_with(|| {
            all.push((root, Vec::new()));
            all.len() - 1
        });
        all[at].1.push(change.clone());
    }
    (groups, all)
}

fn units(before: &State, after: &State, changes: &[Value]) -> Result<Vec<Unit>> {
    let (_, mut units) = grouped(changes, |change| places(before, after, change));
    let order = Order::of(before, after);
    units.sort_by_key(|(place, _)| order.at(*place));
    units.into_iter().map(|(_, changes)| Unit::new(changes)).collect()
}

/// A board that is too big, section by section.
fn cut(before: &State, after: &State, changes: &[Value], depth: usize) -> Result<Vec<Unit>> {
    let (groups, mut units) = grouped(changes, |change| sections(before, after, depth, change));
    let (start, end) = (groups.root(Section::Start), groups.root(Section::End));
    units.sort_by_key(|(root, _)| {
        if *root == start {
            0
        } else if *root == end {
            2
        } else {
            1
        }
    });
    units.into_iter().map(|(_, changes)| Unit::new(changes)).collect()
}

fn small_enough(states: [&State; 2], limit: u64, depth: usize, unit: Unit, out: &mut Vec<Unit>) -> Result<()> {
    if unit.size <= limit || depth > DEEPEST || unit.changes.len() == 1 {
        out.push(unit);
        return Ok(());
    }
    let [before, after] = states;
    for unit in cut(before, after, &unit.changes, depth)? {
        small_enough(states, limit, depth + 1, unit, out)?;
    }
    Ok(())
}

/// Lists of changes, none bigger than `most` bytes unless one change alone is.
pub fn split(before: &State, after: &State, changes: &[Value], most: u64) -> Result<Vec<Vec<Value>>> {
    let mut small = Vec::new();
    for unit in units(before, after, changes)? {
        small_enough([before, after], most, 1, unit, &mut small)?;
    }
    let mut parts: Vec<Unit> = Vec::new();
    for unit in small {
        match parts.last_mut().filter(|part| part.size + unit.size <= most) {
            Some(part) => {
                part.changes.extend(unit.changes);
                part.size += unit.size;
            }
            None => parts.push(unit),
        }
    }
    Ok(parts.into_iter().map(|part| part.changes).collect())
}
