// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `distribute-space` of `app.common.geom.shapes.flex-layout.layout-data`: the free space among some sizes that have a limit.

use crate::geom::number::close;
use crate::refused::{Refused, Result};

/// What can grow.
#[derive(Clone, Copy, Debug)]
pub struct Share {
    /// `None` before it has anything.
    pub now: Option<f64>,
    pub least: f64,
    pub most: f64,
}

/// Each one grows the same until its limit, and what is left goes among the others again.
#[allow(clippy::neg_cmp_op_on_partial_ord, reason = "a NaN goes on and is refused, as it fails in Penpot")]
pub fn distribute(taken: f64, available: f64, shares: &mut [Share]) -> Result<()> {
    let mut free = available - taken;
    while !(free <= 0.0) {
        let left = one_round(free, shares);
        if !(left <= free) {
            return Err(Refused::new("the free space of a layout cannot be shared among its layers"));
        }
        if left <= 0.0 || left == free {
            break;
        }
        free = left;
    }
    Ok(())
}

/// `add-space-to-items`, with what is left.
fn one_round(free: f64, shares: &mut [Share]) -> f64 {
    let growing = shares.iter().filter(|share| !close(share.now.unwrap_or(0.0), share.most)).count();
    let each = free / growing as f64;
    let mut left = free;
    for share in shares {
        let now = share.now.unwrap_or(share.least);
        let more = if now + each > share.most { share.most - now } else { each };
        share.now = Some(now + more);
        left -= more;
    }
    left
}

#[cfg(test)]
mod tests {
    use super::*;

    fn share(least: f64, most: f64) -> Share {
        Share { now: None, least, most }
    }

    #[test]
    fn what_one_does_not_take_goes_to_the_others() {
        let mut shares = [share(10.0, 20.0), share(10.0, f64::INFINITY), share(10.0, f64::INFINITY)];
        distribute(30.0, 90.0, &mut shares).unwrap();
        assert_eq!(shares.map(|share| share.now.unwrap()), [20.0, 35.0, 35.0]);
    }

    #[test]
    fn a_limit_below_the_least_is_refused() {
        assert!(distribute(10.0, 20.0, &mut [share(10.0, 5.0)]).is_err());
        assert!(distribute(f64::NAN, 20.0, &mut [share(10.0, 50.0)]).is_err());
    }
}
