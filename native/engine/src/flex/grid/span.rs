// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The cells that take several columns or rows: `set-auto-multi-span` and `set-flex-multi-span` of `layout-data`.

use std::ops::Range;

use super::lane::{Space, first_shape};
use super::track::{Kind, Side, Track};
use super::{Child, Placed};
use crate::flex::bounds_map::BoundsMap;
use crate::flex::least_size::{strict_height, strict_width};
use crate::flex::points::greatest;
use crate::refused::{Refused, Result};
use crate::value::{Map, Value};

/// What was given to each one, if it was.
type Given = Vec<Option<f64>>;

/// A cell that takes several.
struct Wide<'a> {
    from: f64,
    span: f64,
    cell: &'a Value,
}

/// The size that a layer needs with its margins. Without a layer there are only zeros.
pub fn needed(map: &BoundsMap, side: Side, child: Option<&Child>) -> Result<f64> {
    let Some(child) = child else { return Ok(0.0) };
    Ok(match side {
        Side::Column => child.item.margin_width() + strict_width(map, child)?,
        Side::Row => child.item.margin_height() + strict_height(map, child)?,
    })
}

/// `size-to-allocate`.
fn to_give(map: &BoundsMap, placed: &Placed, space: &Space, wide: &Wide) -> Result<f64> {
    let child = placed.child(&first_shape(wide.cell));
    Ok(needed(map, space.side, child)? - space.gap * (wide.span - 1.0))
}

/// From the ones that take less to the ones that take more.
fn wides(cells: &Map, side: Side) -> Result<Vec<Wide<'_>>> {
    let walked = cells.walk().ok_or_else(|| Refused::new("a layer of a grid has an id of another kind"))?;
    let mut wides = Vec::new();
    for (_, cell) in walked {
        let (from, span) = side.of(cell.as_map().ok_or_else(|| Refused::new("a cell of a grid is not a map"))?)?;
        if span > 1.0 {
            wides.push(Wide {
                from: from - 1.0,
                span,
                cell,
            });
        }
    }
    wides.sort_by(|one, other| one.span.total_cmp(&other.span));
    Ok(wides)
}

fn range(from: f64, to: f64, count: usize) -> Result<Range<usize>> {
    if from >= 0.0 && from <= to && to <= count as f64 {
        Ok(from as usize..to as usize)
    } else {
        Err(Refused::new("a cell of a grid goes out of its columns or rows"))
    }
}

impl Wide<'_> {
    /// The ones that it takes, but never the last one of the grid, as Penpot counts here.
    fn clamped(&self, count: usize) -> Result<Range<usize>> {
        let last = count as f64 - 1.0;
        let clamp = |at: f64| {
            if at < 0.0 {
                0.0
            } else if at > last {
                last
            } else {
                at
            }
        };
        range(clamp(self.from), clamp(self.from + self.span), count)
    }

    fn has_fraction(&self, tracks: &[Track]) -> Result<bool> {
        Ok(tracks[self.clamped(tracks.len())?].iter().any(|track| track.kind == Kind::Flex))
    }
}

fn apply(tracks: &mut [Track], given: &Given) {
    for (track, given) in tracks.iter_mut().zip(given) {
        track.size = greatest(track.size, given.unwrap_or(0.0));
    }
}

/// `set-auto-multi-span`: the cells without a track that takes a part of the free space.
pub fn across_autos(map: &BoundsMap, placed: &Placed, space: &Space, tracks: &mut [Track]) -> Result<()> {
    let mut given: Given = vec![None; tracks.len()];
    for wide in wides(&placed.cells, space.side)? {
        if wide.has_fraction(tracks)? {
            continue;
        }
        let mut left = to_give(map, placed, space, &wide)?;
        let mut autos = Vec::new();
        for at in wide.clamped(tracks.len())? {
            if tracks[at].kind == Kind::Auto {
                autos.push(at);
            } else {
                left -= tracks[at].size;
            }
        }
        let without: Vec<usize> = autos.iter().copied().filter(|at| given[*at].is_none()).collect();
        left = give(&mut given, tracks, &without, greatest(left, 0.0));
        give(&mut given, tracks, &autos, greatest(left, 0.0));
    }
    apply(tracks, &given);
    Ok(())
}

/// `allocate-auto-tracks`: gives back what is left.
fn give(given: &mut Given, tracks: &[Track], autos: &[usize], mut left: f64) -> f64 {
    for (done, at) in autos.iter().enumerate() {
        let equal = left / (autos.len() - done) as f64;
        let size = greatest(greatest(given[*at].unwrap_or(0.01), equal), tracks[*at].size);
        given[*at] = Some(size);
        left -= size;
    }
    left
}

/// `set-flex-multi-span` with `allocate-flex-tracks`: the cells with a track that takes a part of the free space.
pub fn across_fractions(map: &BoundsMap, placed: &Placed, space: &Space, tracks: &mut [Track]) -> Result<()> {
    let mut given: Given = vec![None; tracks.len()];
    for wide in wides(&placed.cells, space.side)? {
        if !wide.has_fraction(tracks)? {
            continue;
        }
        let taken = range(wide.from, wide.from + wide.span, tracks.len())?;
        let (mut left, mut fractions) = (to_give(map, placed, space, &wide)?, 0.0);
        for track in &tracks[taken.clone()] {
            if track.kind == Kind::Flex {
                fractions += track.value;
            } else {
                left -= track.size;
            }
        }
        let fraction = greatest(left, 0.0) / fractions;
        for at in taken.filter(|at| tracks[*at].kind == Kind::Flex) {
            let wanted = greatest(fraction * tracks[at].value, given[at].unwrap_or(0.01));
            given[at] = Some(greatest(wanted, tracks[at].size));
        }
    }
    apply(tracks, &given);
    Ok(())
}
