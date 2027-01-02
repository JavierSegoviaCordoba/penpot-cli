// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The time of everything that waits. In the proofs it goes faster, so nothing waits for real.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

const HURRY: u32 = 1000;
const QUICK: u32 = 100;
/// The least that is waited for real for what another thread gives.
const LEAST: Duration = Duration::from_millis(20);

#[derive(Clone, Debug)]
enum Pace {
    /// The real time, this many times faster.
    Times(u32),
    /// The milliseconds that somebody waited, and nothing of what the work takes.
    Waited(Arc<AtomicU64>),
}

#[derive(Clone, Debug)]
pub struct Clock {
    began: Instant,
    pace: Pace,
}

impl Clock {
    fn with(pace: Pace) -> Self {
        Self { began: Instant::now(), pace }
    }

    pub fn real() -> Self {
        Self::with(Pace::Times(1))
    }

    /// The real one with its limits shorter: it goes on between two looks at it, as the one of `hurried` does not.
    pub fn quick() -> Self {
        Self::with(Pace::Times(QUICK))
    }

    pub fn hurried() -> Self {
        Self::with(Pace::Waited(Arc::default()))
    }

    /// Since it began.
    pub fn now(&self) -> Duration {
        match &self.pace {
            Pace::Times(times) => self.began.elapsed() * *times,
            Pace::Waited(waited) => Duration::from_millis(waited.load(Ordering::Relaxed)),
        }
    }

    /// From a moment of this clock until now. Never less than nothing: to take one time from another breaks the program when they are the other way round.
    pub fn since(&self, then: Duration) -> Duration {
        self.now().saturating_sub(then)
    }

    /// How much is waited for real.
    fn real_time(&self, time: Duration) -> Duration {
        match self.pace {
            Pace::Times(times) => time / times,
            Pace::Waited(_) => time / HURRY,
        }
    }

    /// How long the server has to answer. It works in real time, also when the waits do not last.
    pub fn for_server(&self, time: Duration) -> Duration {
        match self.pace {
            Pace::Times(_) => self.limit(time),
            Pace::Waited(_) => time,
        }
    }

    /// The same for what another thread gives.
    fn limit(&self, time: Duration) -> Duration {
        time.min(self.real_time(time).max(LEAST))
    }

    fn count(&self, time: Duration) {
        if let Pace::Waited(waited) = &self.pace {
            waited.fetch_add(time.as_millis() as u64, Ordering::Relaxed);
        }
    }

    pub fn sleep(&self, time: Duration) {
        std::thread::sleep(self.real_time(time));
        self.count(time);
    }

    /// What comes before the time is over.
    pub fn wait<T>(&self, of: &Receiver<T>, time: Duration) -> Result<T, RecvTimeoutError> {
        let came = of.recv_timeout(self.limit(time));
        if matches!(came, Err(RecvTimeoutError::Timeout)) {
            self.count(time);
        }
        came
    }
}

/// A time in words.
pub fn seconds(time: Duration) -> String {
    let seconds = time.as_secs_f64().round() as u64;
    if seconds < 60 {
        format!("{seconds} s")
    } else {
        format!("{} min {} s", seconds / 60, seconds % 60)
    }
}
