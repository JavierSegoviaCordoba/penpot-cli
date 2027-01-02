// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The time of everything that waits. In the proofs it goes a thousand times faster, so nothing waits for real.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

const HURRY: u32 = 1000;
/// The least that is waited for real for what another thread gives.
const LEAST: Duration = Duration::from_millis(20);

#[derive(Clone, Debug)]
pub struct Clock {
    began: Instant,
    /// The milliseconds that somebody waited, when it goes faster.
    waited: Option<Arc<AtomicU64>>,
}

impl Clock {
    pub fn real() -> Self {
        Self {
            began: Instant::now(),
            waited: None,
        }
    }

    pub fn hurried() -> Self {
        Self {
            waited: Some(Arc::default()),
            ..Self::real()
        }
    }

    /// Since it began.
    pub fn now(&self) -> Duration {
        match &self.waited {
            Some(waited) => Duration::from_millis(waited.load(Ordering::Relaxed)),
            None => self.began.elapsed(),
        }
    }

    /// How much is waited for real.
    fn real_time(&self, time: Duration) -> Duration {
        if self.waited.is_some() { time / HURRY } else { time }
    }

    fn count(&self, time: Duration) {
        if let Some(waited) = &self.waited {
            waited.fetch_add(time.as_millis() as u64, Ordering::Relaxed);
        }
    }

    pub fn sleep(&self, time: Duration) {
        std::thread::sleep(self.real_time(time));
        self.count(time);
    }

    /// What comes before the time is over.
    pub fn wait<T>(&self, of: &Receiver<T>, time: Duration) -> Result<T, RecvTimeoutError> {
        let came = of.recv_timeout(time.min(self.real_time(time).max(LEAST)));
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
