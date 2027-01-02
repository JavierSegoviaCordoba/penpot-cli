// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The columns and the rows that take a part of the free space, the `fr` unit: `set-fr-value` and its neighbours of `layout-data`.

use super::track::{Kind, Track};
use crate::flex::points::greatest;
use crate::geom::number::almost_zero;

/// `tracks-total-frs`.
pub fn total_fractions(tracks: &[Track]) -> f64 {
    let flexible = tracks.iter().filter(|track| track.kind == Kind::Flex);
    flexible.fold(0.0, |total, track| total + greatest(1.0, track.value))
}

/// `min-fr-value`: the least one with which every track holds what it has.
pub fn least_fraction(tracks: &[Track]) -> f64 {
    let flexible = tracks.iter().filter(|track| track.kind == Kind::Flex && track.value > 0.0);
    flexible.fold(0.01, |least, track| greatest(least, track.size / track.value))
}

/// `set-fr-value`: what the small ones need is taken from the others. Each round leaves at least one more with its own size, so it ends.
pub fn share(tracks: &mut [Track], fraction: f64, auto: bool) {
    let flexible: Vec<usize> = (0..tracks.len()).filter(|at| tracks[*at].kind == Kind::Flex).collect();
    let mut sizes: Vec<f64> = flexible.iter().map(|at| fraction * tracks[*at].value).collect();
    loop {
        let (mut pending, mut free) = (0.0, 0.0);
        for (size, at) in sizes.iter_mut().zip(&flexible) {
            let track = &tracks[*at];
            if *size <= track.size {
                pending += track.size - *size;
                *size = track.size;
            } else {
                free += track.value;
            }
        }
        if auto || free == 0.0 || almost_zero(pending) {
            break;
        }
        let less = pending / free;
        for (size, at) in sizes.iter_mut().zip(&flexible) {
            let full = *size <= tracks[*at].size;
            if !full {
                *size -= less * tracks[*at].value;
            }
        }
    }
    for (size, at) in sizes.into_iter().zip(flexible) {
        tracks[at].size = greatest(tracks[at].size, size);
    }
}
