// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The ids that Penpot makes, version 8: 56 random bits of who makes them, the milliseconds since 2022 and a count of 14 bits.
//! From `self.v8` of `app/common/uuid_impl.js` of Penpot.

use std::time::{SystemTime, UNIX_EPOCH};

use super::Uuid;
use super::random::random_bits;

/// 2022-01-01T00:00:00Z.
const SINCE: u128 = 1_640_995_200_000;
const MOST: u64 = 0x3fff;
/// Without the 4 bits of the tag, which are 0 when nobody sets it.
const WHO: u64 = 0xffff_ffff_ffff_f0ff;

pub struct TimeIds {
    who: u64,
    last: u64,
    count: u64,
    made: u64,
}

impl TimeIds {
    pub fn new() -> Self {
        Self {
            who: random_bits() & WHO,
            last: 0,
            count: random_bits() & MOST,
            made: 0,
        }
    }

    pub fn next(&mut self) -> Uuid {
        loop {
            if let Some(id) = self.at(now()) {
                return Uuid::from_u128(id);
            }
            std::hint::spin_loop();
        }
    }

    /// Nothing when all the ones of this millisecond are taken.
    fn at(&mut self, now: u64) -> Option<u128> {
        if now == self.last {
            if self.made == MOST {
                return None;
            }
            self.count = (self.count + 1) & MOST;
            self.made += 1;
        } else {
            if now < self.last {
                // The clock went back: as another one, so that no id of before is made again.
                self.who = random_bits() & WHO;
            }
            self.last = now;
            self.count = random_bits() & MOST;
            self.made = 0;
        }
        let high = 0x8000 | (self.who & 0xffff_ffff_ffff_0fff);
        let low = 0x8000_0000_0000_0000 | ((now << 14) & 0x3fff_ffff_ffff_c000) | self.count;
        Some((u128::from(high) << 64) | u128::from(low))
    }
}

fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_millis());
    since.saturating_sub(SINCE) as u64
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn an_id_has_who_made_it_the_time_and_the_count() {
        let mut ids = TimeIds {
            who: 0x0123_4567_89ab_c0ef,
            last: 5,
            count: MOST,
            made: 0,
        };
        assert_eq!(ids.at(5), Some(0x0123_4567_89ab_80ef_8000_0000_0001_4000));
        assert_eq!(ids.at(5), Some(0x0123_4567_89ab_80ef_8000_0000_0001_4001));
    }

    #[test]
    fn a_full_millisecond_waits_for_the_next_one() {
        let mut ids = TimeIds::new();
        let made: HashSet<_> = std::iter::from_fn(|| ids.at(7)).collect();
        assert_eq!(made.len(), MOST as usize + 1);
        assert_eq!(ids.at(7), None);
        assert!(ids.at(8).is_some_and(|id| !made.contains(&id)));
    }

    #[test]
    fn a_clock_that_goes_back_makes_no_id_of_before() {
        let mut ids = TimeIds::new();
        let before = ids.at(9).unwrap();
        assert_ne!(ids.at(8).unwrap() >> 64, before >> 64);
        assert_ne!(ids.at(9).unwrap() >> 64, before >> 64);
    }
}
