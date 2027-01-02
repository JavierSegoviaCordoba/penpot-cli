// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The sizes of all the columns, or of all the rows: the middle of `calc-layout-data` of `app.common.geom.shapes.grid-layout.layout-data`.

use super::Placed;
use super::fraction::{least_fraction, share, total_fractions};
use super::span::{across_autos, across_fractions, needed};
use super::track::{Kind, Side, Track, total, tracks};
use crate::cljs::kw;
use crate::flex::bounds_map::BoundsMap;
use crate::flex::layout::Place;
use crate::flex::points::{greatest, least};
use crate::refused::Result;
use crate::value::{Point, Shape, Value};

/// The space for the columns or for the rows.
pub struct Space {
    pub side: Side,
    pub size: f64,
    pub gap: f64,
    pub auto: bool,
    pub place: Place,
}

/// The columns or the rows with the gap that there is at last among them.
pub struct Lane {
    pub tracks: Vec<Track>,
    pub gap: f64,
    total: f64,
    total_gap: f64,
}

impl Lane {
    /// Where each one begins.
    pub fn start(&mut self, origin: Point, along: impl Fn(f64) -> Point) {
        let mut start = origin;
        for track in &mut self.tracks {
            track.start = start;
            start = start.plus(along(track.size + self.gap));
        }
    }
}

impl Space {
    /// What is left before the first one when they go at the end or at the center.
    pub fn before(&self, lane: &Lane) -> Option<f64> {
        let free = self.size - (lane.total + lane.total_gap);
        match self.place {
            Place::End if !self.auto => Some(free),
            Place::Center if !self.auto => Some(free / 2.0),
            _ => None,
        }
    }

    /// The same when the gaps go around them too.
    pub fn around(&self, lane: &Lane) -> Option<f64> {
        match self.place {
            Place::Around if !self.auto => Some(lane.gap / 2.0),
            Place::Evenly if !self.auto => Some(lane.gap),
            _ => None,
        }
    }

    fn final_gap(&self, count: f64, total: f64) -> f64 {
        let free = self.size - total;
        match self.place {
            _ if self.auto => self.gap,
            Place::Evenly => greatest(self.gap, free / (count + 1.0)),
            Place::Around => greatest(self.gap, free / count),
            Place::Between if count == 1.0 => greatest(self.gap, self.gap),
            Place::Between => greatest(self.gap, free / (count - 1.0)),
            _ => self.gap,
        }
    }
}

pub fn lane(map: &BoundsMap, parent: &Shape, placed: &Placed, space: &Space) -> Result<Lane> {
    let mut tracks = tracks(parent, space.side, space.size)?;
    let count = tracks.len() as f64;
    let total_gap = space.gap * (count - 1.0);
    fit_single(map, placed, space.side, &mut tracks)?;
    across_autos(map, placed, space, &mut tracks)?;
    let fixed = tracks
        .iter()
        .filter(|track| track.kind != Kind::Flex)
        .fold(0.0, |sum, track| sum + track.size);
    let fractions = total_fractions(&tracks);
    across_fractions(map, placed, space, &mut tracks)?;
    let free = greatest(0.0, space.size - (fixed + total_gap));
    let fraction = if space.auto {
        least_fraction(&tracks)
    } else if fractions == 0.0 {
        0.0
    } else {
        Some(free / fractions).filter(|fraction| fraction.is_finite()).unwrap_or(0.0)
    };
    share(&mut tracks, fraction, space.auto);
    if space.place == Place::Stretch {
        stretch(&mut tracks, space, total_gap);
    }
    let total = total(&tracks);
    Ok(Lane {
        gap: space.final_gap(count, total),
        tracks,
        total,
        total_gap,
    })
}

/// `stretch-tracks`: the free space among the ones that take the size of what they have.
fn stretch(tracks: &mut [Track], space: &Space, total_gap: f64) {
    let free = greatest(0.0, if space.auto { 0.0 } else { space.size - (total(tracks) + total_gap) });
    let count = tracks.iter().filter(|track| track.kind == Kind::Auto).count() as f64;
    for track in tracks.iter_mut().filter(|track| track.kind == Kind::Auto) {
        track.size = least(track.size + free / count, track.most);
    }
}

/// `set-auto-base-size`: as big as the biggest layer that is only in it.
fn fit_single(map: &BoundsMap, placed: &Placed, side: Side, tracks: &mut [Track]) -> Result<()> {
    for child in &placed.children {
        let Some(cell) = placed.cells.find(&child.shape.id().into()).and_then(Value::as_map) else {
            continue;
        };
        let (at, span) = side.of(cell)?;
        let track = tracks.iter_mut().enumerate().find(|(index, _)| *index as f64 == at - 1.0);
        if let Some((_, track)) = track.filter(|(_, track)| span == 1.0 && matches!(track.kind, Kind::Flex | Kind::Auto)) {
            track.size = greatest(track.size, needed(map, side, Some(child))?);
        }
    }
    Ok(())
}

/// The layer that says how big a cell has to be.
pub fn first_shape(cell: &Value) -> Value {
    cell.get(kw::SHAPES)
        .items()
        .and_then(|shapes| shapes.first().cloned())
        .unwrap_or(Value::Nil)
}
