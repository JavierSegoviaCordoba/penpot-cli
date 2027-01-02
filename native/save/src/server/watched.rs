// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A big file may take Penpot minutes, so a request has a lot of time: meanwhile Penpot is asked whether it is there, and when it is not, for a while, the
//! request is an error. One that was lost on its way, or with a Penpot that started again, would be waited for without end, so that has a limit too.

use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::Duration;

use super::Server;
use super::clock::seconds;
use super::http::{Answer, Body, Failed, Stop, Take};

/// How long is waited from the first sign that Penpot may be down.
const DEAF: Duration = Duration::from_secs(30);
/// What a request still has once Penpot is there again: it may not know of it any more.
const BACK: Duration = Duration::from_mins(3);
/// The most that a request can take.
const MOST: Duration = Duration::from_mins(30);
/// How often it is asked.
const EVERY: Duration = Duration::from_secs(5);

impl Server {
    /// Whether Penpot answers now.
    pub fn is_there(&self) -> bool {
        self.door.is_there(self.clock.for_server(EVERY))
    }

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
        let mut back = None;
        loop {
            match self.clock.wait(&answer, EVERY) {
                Ok(answer) => return answer,
                Err(RecvTimeoutError::Disconnected) => return Err(Failed::silent(format!("{name} was broken in the middle"))),
                Err(RecvTimeoutError::Timeout) => {}
            }
            if self.is_there() {
                if down.take().is_some() {
                    back = Some(self.clock.now());
                }
                if self.clock.since(began) >= MOST || back.is_some_and(|back| self.clock.since(back) >= BACK) {
                    stop.stop();
                    let took = seconds(self.clock.since(began));
                    return Err(Failed::silent(format!("{name} has no answer after {took}, and Penpot is there")));
                }
                self.say(&format!("Penpot works in {name}, {}", seconds(self.clock.since(began))));
                continue;
            }
            let silent = self.clock.since(*down.get_or_insert_with(|| self.clock.now()));
            if silent >= DEAF {
                stop.stop();
                let why = format!("Penpot is not there: it has not answered for {}, in {name}", seconds(silent));
                return Err(Failed::silent(why));
            }
            self.say(&format!("Penpot may be down, it has not answered for {}, in {name}", seconds(silent)));
        }
    }
}
