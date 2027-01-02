// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Reads the next ones while one is worked on. Only for what changes nothing in the server.

use std::collections::VecDeque;
use std::thread;

use anyhow::{Result, anyhow};

/// Gives to `take` what `read` makes of each one, in their order. At most `ahead` are read or wait while another one is worked on, so no more than these are
/// in memory. The first error ends it.
pub fn read_ahead<T: Sync, R: Send>(
    all: &[T],
    ahead: usize,
    read: impl Fn(&T) -> Result<R> + Sync,
    mut take: impl FnMut(&T, R) -> Result<()>,
) -> Result<()> {
    let read = &read;
    thread::scope(|scope| {
        let mut todo = all.iter();
        let mut begun = VecDeque::new();
        loop {
            while begun.len() < ahead.max(1)
                && let Some(one) = todo.next()
            {
                begun.push_back((one, scope.spawn(move || read(one))));
            }
            let Some((one, reading)) = begun.pop_front() else {
                return Ok(());
            };
            let was_read = reading
                .join()
                .map_err(|_| anyhow!("what was read ahead stopped by a fault of this program"))??;
            // The place that it leaves is taken while this one is worked on.
            if let Some(next) = todo.next() {
                begun.push_back((next, scope.spawn(move || read(next))));
            }
            take(one, was_read)?;
        }
    })
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use anyhow::bail;

    use super::read_ahead;

    #[test]
    fn all_come_in_their_order_and_few_wait() {
        let waiting = AtomicUsize::new(0);
        let (mut most, mut came) = (0, Vec::new());
        let all: Vec<u32> = (0..50).collect();
        let read = |one: &u32| {
            waiting.fetch_add(1, Ordering::SeqCst);
            Ok(one * 2)
        };
        read_ahead(&all, 3, read, |_, double| {
            most = most.max(waiting.fetch_sub(1, Ordering::SeqCst));
            came.push(double);
            Ok(())
        })
        .unwrap();
        assert_eq!(came, all.iter().map(|one| one * 2).collect::<Vec<_>>());
        // The three of ahead, and the one that is worked on.
        assert!(most <= 4, "{most}");
    }

    #[test]
    fn the_first_error_ends_it() {
        let mut came = Vec::new();
        let read = |one: &u32| if *one == 2 { bail!("no {one}") } else { Ok(*one) };
        let ended = read_ahead(&[0, 1, 2, 3, 4], 2, read, |_, one| {
            came.push(one);
            Ok(())
        });
        assert_eq!(ended.unwrap_err().to_string(), "no 2");
        assert_eq!(came, [0, 1]);
    }
}
