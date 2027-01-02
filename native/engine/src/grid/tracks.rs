// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The columns and the rows of a grid, and a new one with its cells: `add-grid-track`.

use super::cells::{Area, Cells, new_cell};
use crate::cljs::{Keyword, kw};
use crate::refused::{Refused, Result};
use crate::value::{Shape, Value};

/// Which of both is added.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Track {
    Column,
    Row,
}

impl Track {
    fn key(self) -> Keyword {
        match self {
            Self::Column => kw::LAYOUT_GRID_COLUMNS,
            Self::Row => kw::LAYOUT_GRID_ROWS,
        }
    }

    fn other(self) -> Self {
        match self {
            Self::Column => Self::Row,
            Self::Row => Self::Column,
        }
    }

    /// The attributes of a cell: where it starts, and how many of these it takes.
    pub fn attributes(self) -> (Keyword, Keyword) {
        match self {
            Self::Column => (kw::COLUMN, kw::COLUMN_SPAN),
            Self::Row => (kw::ROW, kw::ROW_SPAN),
        }
    }

    pub fn side(self, area: &Area) -> (f64, f64) {
        match self {
            Self::Column => (area.column, area.column_span),
            Self::Row => (area.row, area.row_span),
        }
    }
}

/// `default-track-value`
pub fn default_track() -> Value {
    Value::map([(kw::TYPE, kw::FLEX.into()), (Keyword::new("value"), 1.0.into())])
}

pub fn set_tracks(shape: &mut Shape, track: Track, all: Vec<Value>) {
    shape.set(track.key(), Value::vector(all));
}

pub fn tracks(shape: &Shape, track: Track) -> Result<Vec<Value>> {
    let tracks = shape.get(track.key());
    let tracks = tracks
        .items()
        .ok_or_else(|| Refused::new("the columns or the rows of a grid are not a list"))?;
    Ok(tracks.to_vec())
}

/// Without `index` it goes after the last one.
pub fn add(shape: &mut Shape, cells: &mut Cells, track: Track, index: Option<usize>, value: Value) -> Result<()> {
    let mut all = tracks(shape, track)?;
    let index = index.unwrap_or(all.len());
    if index > all.len() {
        return Err(Refused::new("a grid has not so many columns or rows"));
    }
    let number = index as f64 + 1.0;
    let (place, span) = track.attributes();
    let areas = cells.iter().map(|(_, cell)| Area::of(cell)).collect::<Result<Vec<_>>>()?;
    let mut areas = areas.iter().map(|area| (track.side(area), track.other().side(area)));
    let mut taken = Vec::new();
    cells.change_all(|cell| {
        let Some(((mut from, mut long), across)) = areas.next() else { return };
        if from >= number {
            from += 1.0;
            cell.set(place, from);
        } else if long > 1.0 && from + (long - 1.0) >= number {
            long += 1.0;
            cell.set(span, long);
        }
        if number >= from && number < from + long {
            taken.push(across);
        }
    });
    for at in 0..tracks(shape, track.other())?.len() {
        let at = at as f64 + 1.0;
        if !taken.iter().any(|(from, long)| at >= *from && at < from + long) {
            let (row, column) = match track {
                Track::Column => (at, number),
                Track::Row => (number, at),
            };
            cells.put(new_cell(&Area::single(row, column)));
        }
    }
    all.insert(index, value);
    set_tracks(shape, track, all);
    Ok(())
}
