// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What the server keeps.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::Sender;

use penpot_save::state::State;
use penpot_sync_engine::cljs::{Keyword, Uuid, random_id};
use penpot_sync_engine::value::Value;

use super::commands;
use super::faults::Faults;

pub struct Version {
    pub id: Uuid,
    pub label: String,
    pub state: State,
    pub revn: u64,
    /// Penpot made it before it put another one back.
    pub is_copy: bool,
}

pub struct Kept {
    pub state: State,
    pub revn: u64,
    pub versions: Vec<Version>,
}

/// A connection of the notifications.
pub struct Listener {
    pub session: Uuid,
    pub file: Uuid,
    pub tell: Sender<Value>,
}

pub struct World {
    pub files: HashMap<Uuid, Kept>,
    pub faults: Faults,
    pub is_down: bool,
    /// It takes what comes and never answers.
    pub is_silent: bool,
    /// The saves of each one that it took: the file, the session and how many changes.
    pub saves: Vec<(Uuid, Option<Uuid>, usize)>,
    /// The libraries that were marked as taken, by file.
    pub taken: Vec<(Uuid, Uuid)>,
    /// The pages that somebody has open.
    pub open: HashSet<(Uuid, Uuid)>,
    pub listeners: Vec<Listener>,
    /// Whether the notifications work.
    pub hears: bool,
    /// A save that did not arrive yet.
    pub on_its_way: Option<Value>,
    /// Every header and body that came, to look for what must not be there.
    pub asked: Vec<String>,
}

impl Kept {
    pub fn value(&self) -> Value {
        let mut state = self.state.clone();
        state.file.set(Keyword::new("revn"), self.revn as f64);
        state.to_value()
    }

    pub fn give_new_vern(&mut self) {
        let vern = Keyword::new("vern");
        self.state.file.set(vern, (self.state.number(vern) + 1) as f64);
    }

    /// The last one first.
    pub fn keep_version(&mut self, label: &str, is_copy: bool) -> Uuid {
        let id = random_id();
        let version = Version {
            id,
            label: label.into(),
            state: self.state.clone(),
            revn: self.revn,
            is_copy,
        };
        self.versions.insert(0, version);
        id
    }

    pub fn save(&mut self, changes: &[Value]) -> Result<(), String> {
        let mut state = self.state.clone();
        state.apply(changes, 1).map_err(|why| why.to_string())?;
        self.state = state;
        self.revn += 1;
        Ok(())
    }
}

impl World {
    pub fn new(files: impl IntoIterator<Item = Value>) -> Self {
        let keep = |file: Value| {
            let state = State::read(&file).unwrap();
            let revn = state.number(Keyword::new("revn"));
            (
                state.id().unwrap(),
                Kept {
                    state,
                    revn,
                    versions: Vec::new(),
                },
            )
        };
        Self {
            files: files.into_iter().map(keep).collect(),
            faults: Faults::default(),
            is_down: false,
            is_silent: false,
            saves: Vec::new(),
            taken: Vec::new(),
            open: HashSet::new(),
            listeners: Vec::new(),
            hears: true,
            on_its_way: None,
            asked: Vec::new(),
        }
    }

    /// What was on its way is there now, and the server takes it or not. Gives whether it took it.
    pub fn arrives(&mut self) -> bool {
        let save = self.on_its_way.take().expect("a save on its way");
        commands::update(self, &save).is_ok()
    }

    /// Somebody else saves a file.
    pub fn somebody_saves(&mut self, file: Uuid, changes: &[Value]) {
        self.files.get_mut(&file).unwrap().save(changes).unwrap();
        self.saves.push((file, None, changes.len()));
    }

    /// Somebody opens a file in a page.
    pub fn somebody_opens(&mut self, file: Uuid) {
        self.open.insert((file, random_id()));
    }
}
