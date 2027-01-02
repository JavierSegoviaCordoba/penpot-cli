// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Who has each file open: the notifications of Penpot, as its pages use them. With an access token alone nobody can be seen.

mod connection;
mod stream;

use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use anyhow::{Result, bail};
use penpot_sync_engine::cljs::{Uuid, random_id};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::server::Server;
use connection::{Connection, Event};

/// What one that opens the file again waits for, until it is told of our own watcher.
const ANSWER: Duration = Duration::from_millis(1500);
/// What the others have to answer, once it is told of our own.
const OTHERS: Duration = Duration::from_millis(120);
const AGAIN: Duration = Duration::from_secs(1);
/// With these tries left, a watcher that does not answer is changed, and only once: each new one is more work for a server that is slow.
const CHANGED: usize = 8;

type Sessions = Arc<Mutex<FxHashSet<Uuid>>>;

/// A quiet connection that stays in the file while the write goes on.
struct Watcher {
    session: Uuid,
    others: Sessions,
    _connection: Connection,
}

pub struct Presence<'a> {
    server: &'a Server,
    watchers: FxHashMap<Uuid, Watcher>,
    /// The connections of this program, and the ones that the program that uses it says: they are nobody.
    ours: Sessions,
}

fn with<T>(sessions: &Sessions, work: impl FnOnce(&mut FxHashSet<Uuid>) -> T) -> T {
    work(&mut sessions.lock().unwrap_or_else(PoisonError::into_inner))
}

impl<'a> Presence<'a> {
    pub fn new(server: &'a Server, ours: impl IntoIterator<Item = Uuid>) -> Self {
        Self {
            server,
            watchers: FxHashMap::default(),
            ours: Arc::new(Mutex::new(ours.into_iter().collect())),
        }
    }

    /// Takes care of who opens the file from now on.
    pub fn watch(&mut self, file: Uuid) {
        if self.watchers.contains_key(&file) || !self.server.has_session() {
            return;
        }
        let (session, others) = (random_id(), Sessions::default());
        with(&self.ours, |ours| ours.insert(session));
        let (seen, ours) = (others.clone(), self.ours.clone());
        let connection = Connection::open(self.server.door(), file, session, move |event| match event {
            Event::Came(who) if !with(&ours, |ours| ours.contains(&who)) => drop(with(&seen, |seen| seen.insert(who))),
            Event::Left(who) => drop(with(&seen, |seen| seen.remove(&who))),
            _ => {}
        });
        let watcher = Watcher {
            session,
            others,
            _connection: connection,
        };
        self.watchers.insert(file, watcher);
    }

    /// One more connection opens the file, and everyone who has it open answers. `None` if our own watcher is not one of them.
    fn answers(&self, file: Uuid, watcher: Uuid) -> Option<FxHashSet<Uuid>> {
        let clock = &self.server.clock;
        let (sender, events) = channel();
        let session = random_id();
        with(&self.ours, |ours| ours.insert(session));
        let _connection = Connection::open(self.server.door(), file, session, move |event| {
            // The one who asked may have all that it wanted.
            let _ = sender.send(event);
        });
        let mut seen = FxHashSet::default();
        let began = clock.now();
        let mut limit = ANSWER;
        let mut is_ours_there = false;
        while let Some(left) = (began + limit).checked_sub(clock.now()).filter(|left| !left.is_zero()) {
            match clock.wait(&events, left) {
                Ok(Event::Came(who)) if who == watcher => {
                    is_ours_there = true;
                    limit = clock.now() - began + OTHERS;
                }
                Ok(Event::Came(who)) => drop(seen.insert(who)),
                Ok(Event::Left(who)) => drop(seen.remove(&who)),
                Ok(Event::Ended) | Err(_) => break,
            }
        }
        with(&self.ours, |ours| seen.retain(|who| !ours.contains(who)));
        is_ours_there.then_some(seen)
    }

    /// Asks who is there. If our own watcher does not answer, the notifications do not work, as after a very big save, and nobody can be ruled out: it
    /// waits a little and at last says no.
    fn present(&mut self, file: Uuid, tries: usize) -> Result<FxHashSet<Uuid>> {
        for left in (0..=tries).rev() {
            self.watch(file);
            let Some(watcher) = self.watchers.get(&file) else { break };
            if let Some(who) = self.answers(file, watcher.session) {
                return Ok(who);
            }
            if left == CHANGED {
                self.watchers.remove(&file);
            }
            if left > 0 {
                self.server.clock.sleep(AGAIN);
            }
        }
        bail!("refused: the server does not say who has the file open; nothing written. If the session has ended, `penpot-cli login` again")
    }

    /// The last look before writing.
    pub fn check_free(&mut self, file: Uuid, name: &str) -> Result<()> {
        if !self.server.has_session() {
            return Ok(());
        }
        let mut who = self.present(file, 10)?;
        // One who takes long to answer is still there if we saw them come: only who says that they leave is gone.
        if let Some(watcher) = self.watchers.get(&file) {
            who.extend(with(&watcher.others, |others| others.clone()));
        }
        if !who.is_empty() {
            bail!("refused: \"{name}\" is open in a page; nothing written");
        }
        Ok(())
    }

    /// Whether the server still says who has a file open. After a save that is too big for it, it does not for a while. With an access token alone nobody
    /// can be seen, before a save or after it, and that is not a server that does not hear.
    pub fn hears(&mut self, file: Uuid, tries: usize) -> bool {
        !self.server.has_session() || self.present(file, tries).is_ok()
    }

    pub fn let_go(&mut self, file: Uuid) {
        self.watchers.remove(&file);
    }
}
