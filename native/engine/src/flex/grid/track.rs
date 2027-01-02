// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A column or a row of a grid, and how big it is before looking at its layers: `calculate-initial-track-size`.

use crate::cljs::{Keyword, kw};
use crate::grid::Area;
use crate::refused::{Refused, Result};
use crate::value::{Map, Point, Shape, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Column,
    Row,
}

impl Side {
    /// Where a cell begins, from 1, and how many it takes.
    pub fn of(self, cell: &Map) -> Result<(f64, f64)> {
        let area = Area::of(cell)?;
        Ok(match self {
            Self::Column => (area.column, area.column_span),
            Self::Row => (area.row, area.row_span),
        })
    }

    fn key(self) -> Keyword {
        match self {
            Self::Column => kw::LAYOUT_GRID_COLUMNS,
            Self::Row => kw::LAYOUT_GRID_ROWS,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Fixed,
    Percent,
    Auto,
    Flex,
}

#[derive(Clone, Copy, Debug)]
pub struct Track {
    pub kind: Kind,
    /// One that is not there is 0, as JavaScript counts with it.
    pub value: f64,
    pub size: f64,
    pub most: f64,
    pub start: Point,
}

impl Track {
    fn new(track: &Value, total: f64) -> Result<Self> {
        let kind = match track.get(kw::TYPE).as_keyword().map(Keyword::name) {
            Some("fixed") => Kind::Fixed,
            Some("percent") => Kind::Percent,
            Some("auto") => Kind::Auto,
            Some("flex") => Kind::Flex,
            _ => return Err(Refused::new("a column or a row of a grid is of a kind that is not known")),
        };
        let value = track.get(Keyword::new("value"));
        let value = match value.as_number() {
            None if !value.is_nil() => return Err(Refused::new("a column or a row of a grid has a size that is not a number")),
            number => number.unwrap_or(0.0),
        };
        let (size, most) = match kind {
            Kind::Percent => (total * value / 100.0, total * value / 100.0),
            Kind::Fixed => (value, value),
            Kind::Auto | Kind::Flex => (0.01, f64::INFINITY),
        };
        Ok(Self {
            kind,
            value,
            size,
            most,
            start: Point::new(0.0, 0.0),
        })
    }
}

pub fn tracks(parent: &Shape, side: Side, total: f64) -> Result<Vec<Track>> {
    match parent.get(side.key()) {
        Value::Nil => Ok(Vec::new()),
        tracks => {
            let tracks = tracks
                .items()
                .ok_or_else(|| Refused::new("the columns or the rows of a grid are not a list"))?;
            tracks.iter().map(|track| Track::new(track, total)).collect()
        }
    }
}

/// `tracks-total-size`.
pub fn total(tracks: &[Track]) -> f64 {
    tracks.iter().fold(0.0, |total, track| total + track.size)
}
