// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The clock of a write that goes on: another program of the same folder does not take it for a cut one.

use std::fs;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::thread::JoinHandle;
use std::time::Duration;

use anyhow::Result;

use super::History;
use crate::alive::is_alive;

const EVERY: Duration = Duration::from_secs(3);
/// A clock that has not moved for this long has stopped.
const STOPPED: Duration = Duration::from_secs(15);

/// It moves until it is let go.
pub struct Beat {
    history: History,
    id: String,
    stop: Option<Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

fn name(id: &str) -> String {
    format!("{id}.beat")
}

impl History {
    fn beat(&self, id: &str) -> Result<()> {
        self.put(&name(id), std::process::id().to_string().as_bytes())
    }

    pub fn start_clock(&self, id: &str) -> Result<Beat> {
        self.beat(id)?;
        let (stop, stopped) = channel::<()>();
        let (history, own) = (self.clone(), id.to_owned());
        let thread = std::thread::spawn(move || {
            while stopped.recv_timeout(EVERY) == Err(RecvTimeoutError::Timeout) {
                // One that is not written is written the next time.
                let _ = history.beat(&own);
            }
        });
        Ok(Beat {
            history: self.clone(),
            id: id.to_owned(),
            stop: Some(stop),
            thread: Some(thread),
        })
    }

    /// Whether the program that began a write still goes on with it.
    pub fn is_going_on(&self, id: &str) -> bool {
        let path = self.path(&name(id));
        let pid = fs::read_to_string(&path).ok().and_then(|pid| pid.trim().parse().ok());
        let moved = fs::metadata(&path).and_then(|about| about.modified());
        let is_fresh = moved.is_ok_and(|moved| moved.elapsed().is_ok_and(|ago| ago < STOPPED));
        is_fresh && pid.is_some_and(is_alive)
    }
}

impl Drop for Beat {
    fn drop(&mut self) {
        self.stop.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        let _ = fs::remove_file(self.history.path(&name(&self.id)));
    }
}
