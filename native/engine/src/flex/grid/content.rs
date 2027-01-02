// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! How big is what a grid has inside: `app.common.geom.shapes.grid-layout.bounds`.

use super::{Child, Grid};
use crate::flex::bounds_map::BoundsMap;
use crate::flex::layout::Board;
use crate::flex::points::{Sides, pad};
use crate::geom::{Bounds, in_parent};
use crate::refused::Result;
use crate::value::Shape;

/// `layout-content-bounds`, with the grid as it is in `bounds`. `auto`: as in `calc-layout-data`.
pub fn content_bounds(map: &BoundsMap, parent: &Shape, bounds: &Bounds, children: &[Child], auto: bool) -> Result<Bounds> {
    let grid = Grid::of(map, parent, bounds, children, auto)?;
    let own = map.get(parent.id())?;
    let sides = Sides::of(&own);
    let mut points = Vec::new();
    for track in &grid.rows.tracks {
        points.extend([track.start, track.start.plus(sides.down(track.size))]);
    }
    for track in &grid.columns.tracks {
        points.extend([track.start, track.start.plus(sides.across(track.size))]);
    }
    if points.is_empty() {
        return Ok(own);
    }
    Ok(pad(
        &in_parent(&points, &own),
        Board::of(parent)?.written_paddings.map(|padding| -padding),
    ))
}
