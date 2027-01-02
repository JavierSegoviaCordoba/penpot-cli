// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A big file may take Penpot minutes, so there is no limit for a request: meanwhile Penpot is asked whether it is there, and only when it is not, for a
//! while, the request is an error.

use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::Duration;

use super::Server;
use super::clock::seconds;
use super::http::{Answer, Body, Failed, Stop, Take};

/// How long is waited from the first sign that Penpot may be down.
const DEAF: Duration = Duration::from_secs(30);
/// How often it is asked.
const EVERY: Duration = Duration::from_secs(5);

impl Server {
    pub(super) fn ask(&self, method: &'static str, path: &str, body: Body, take: Take) -> Result<Answer, Failed> {
        let name = path.rsplit('/').next().unwrap_or_default();
        let (sender, answer) = channel();
        let (door, to, stop) = (self.door.clone(), path.to_owned(), Stop::default());
        let stopped = stop.clone();
        std::thread::spawn(move || {
            // When nobody waits for it there is nobody to take it.
            let _ = sender.send(door.ask(method, &to, body, &take, &stopped));
        });
        let began = self.clock.now();
        let mut down = None;
        loop {
            match self.clock.wait(&answer, EVERY) {
                Ok(answer) => return answer,
                Err(RecvTimeoutError::Disconnected) => return Err(Failed::silent(format!("{name} was broken in the middle"))),
                Err(RecvTimeoutError::Timeout) => {}
            }
            if self.door.is_there(EVERY) {
                down = None;
                self.say(&format!("Penpot works in {name}, {}", seconds(self.clock.now() - began)));
                continue;
            }
            let silent = self.clock.now() - *down.get_or_insert_with(|| self.clock.now());
            if silent >= DEAF {
                stop.stop();
                let why = format!("Penpot is not there: it has not answered for {}, in {name}", seconds(silent));
                return Err(Failed::silent(why));
            }
            self.say(&format!("Penpot may be down, it has not answered for {}, in {name}", seconds(silent)));
        }
    }
}
