// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A new column or row at the end of a grid, with its cells: `add-grid-track`.

use super::cells::{Area, Cells};
use crate::cljs::{Keyword, kw, next_id};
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

    fn attribute(self) -> Keyword {
        match self {
            Self::Column => kw::COLUMN,
            Self::Row => kw::ROW,
        }
    }
}

pub fn tracks(shape: &Shape, track: Track) -> Result<Vec<Value>> {
    let tracks = shape.get(track.key());
    let tracks = tracks
        .items()
        .ok_or_else(|| Refused::new("the columns or the rows of a grid are not a list"))?;
    Ok(tracks.to_vec())
}

/// With `default-track-value`.
pub fn add(shape: &mut Shape, cells: &mut Cells, track: Track) -> Result<()> {
    let mut all = tracks(shape, track)?;
    let number = all.len() as f64 + 1.0;
    let (place, span) = match track {
        Track::Column => (kw::COLUMN, kw::COLUMN_SPAN),
        Track::Row => (kw::ROW, kw::ROW_SPAN),
    };
    let sides = |area: &Area| match track {
        Track::Column => ((area.column, area.column_span), (area.row, area.row_span)),
        Track::Row => ((area.row, area.row_span), (area.column, area.column_span)),
    };
    let areas = cells.iter().map(|(_, cell)| Area::of(cell)).collect::<Result<Vec<_>>>()?;
    let mut areas = areas.iter().map(sides);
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
            let id: Value = next_id().into();
            cells.0.insert(id.clone(), empty_cell(id, track, number, at));
        }
    }
    all.push(Value::map([(kw::TYPE, kw::FLEX.into()), (Keyword::new("value"), 1.0.into())]));
    shape.set(track.key(), Value::vector(all));
    Ok(())
}

/// With `grid-cell-defaults`.
fn empty_cell(id: Value, track: Track, number: f64, across: f64) -> Value {
    Value::map([
        (kw::ID, id),
        (track.other().attribute(), across.into()),
        (track.attribute(), number.into()),
        (kw::ROW_SPAN, 1.0.into()),
        (kw::COLUMN_SPAN, 1.0.into()),
        (kw::POSITION, kw::AUTO.into()),
        (Keyword::new("align-self"), kw::AUTO.into()),
        (Keyword::new("justify-self"), kw::AUTO.into()),
        (kw::SHAPES, Value::vector(Vec::new())),
    ])
}
