// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What a layer moves and grows to be in its cell: `app.common.geom.shapes.grid-layout.positions`.

use super::track::{Side, Track};
use super::{Child, Grid};
use crate::cljs::{Keyword, kw};
use crate::component::is_absolute;
use crate::flex::child::{Axis, Turn, within};
use crate::flex::layout::Place;
use crate::flex::points::Sides;
use crate::geom::{Bounds, Modifiers, height, intersect, width};
use crate::refused::{Refused, Result};
use crate::value::{Map, Point, Shape};

/// `safe-subvec` with the place of a cell, or nothing when the cell goes out of the grid.
fn taken(tracks: &[Track], (at, span): (f64, f64)) -> Result<Option<&[Track]>> {
    if span < 1.0 {
        return Err(Refused::new("a cell of a grid takes no column or no row"));
    }
    let (from, to) = (at - 1.0, at - 1.0 + span);
    Ok((from >= 0.0 && to <= tracks.len() as f64).then(|| &tracks[from as usize..to as usize]))
}

/// The corner at the end of some tracks, with the gaps among them.
fn end(from: Point, tracks: &[Track], gap: f64, along: impl Fn(f64) -> Point) -> Point {
    let end = tracks.iter().fold(from, |end, track| end.plus(along(track.size)));
    end.plus(along(gap * (tracks.len() as f64 - 1.0)))
}

impl Grid {
    /// `cell-bounds`.
    fn cell_bounds(&self, cell: &Map) -> Result<Option<Bounds>> {
        let columns = taken(&self.columns.tracks, Side::Column.of(cell)?)?;
        let rows = taken(&self.rows.tracks, Side::Row.of(cell)?)?;
        let Some((columns, rows)) = columns.zip(rows) else { return Ok(None) };
        let (across, down) = (|length| self.inside.across(length), |length| self.inside.down(length));
        let from = columns[0].start.minus(self.origin).plus(rows[0].start.minus(self.origin));
        let first = self.origin.plus(from);
        let second = end(first, columns, self.columns.gap, across);
        let third = end(second, rows, self.rows.gap, down);
        Ok(Some([first, second, third, end(first, rows, self.rows.gap, down)]))
    }

    /// Whether `get-cell-data` finds the cell, which only looks at where it begins.
    fn has(&self, cell: &Map) -> Result<bool> {
        let begins = |tracks: &[Track], (at, _): (f64, f64)| at >= 1.0 && at <= tracks.len() as f64;
        Ok(begins(&self.columns.tracks, Side::Column.of(cell)?) && begins(&self.rows.tracks, Side::Row.of(cell)?))
    }

    /// `child-modifiers`. In a cell that goes out of the grid, a layer that fills it gets as small as it can and nothing moves.
    pub fn child_modifiers(&self, parent: &Shape, bounds: &Bounds, child: &Child, cell: &Map) -> Result<Modifiers> {
        if is_absolute(child.shape) || !self.has(cell)? {
            return Ok(Modifiers::default());
        }
        let inside = self.cell_bounds(cell)?;
        let space = inside.map_or((0.0, 0.0), |inside| (width(&inside), height(&inside)));
        let (size, grown) = fill(bounds, child, space)?;
        let delta = inside.map_or(Point::new(0.0, 0.0), |inside| delta(parent, child, cell, &inside, size));
        Modifiers::default().with(&grown).with_move(delta)
    }
}

/// `fill-modifiers`: the size that the layer will have and how it gets there.
fn fill(parent: &Bounds, child: &Child, space: (f64, f64)) -> Result<((f64, f64), Modifiers)> {
    let (item, own) = (&child.item, Sides::of(&child.bounds));
    let (mut size, mut grown) = ((own.width, own.height), Modifiers::default());
    if !(item.fills_width || item.fills_height) {
        return Ok((size, grown));
    }
    let turn = Turn::of(parent)?;
    if item.fills_width {
        size.0 = within(space.0, &Axis::width(item, item.min_width));
        grown = grown.with(&turn.resize(own.origin, size.0 / own.width, 1.0)?);
    }
    if item.fills_height {
        size.1 = within(space.1, &Axis::height(item, item.min_height));
        grown = grown.with(&turn.resize(own.origin, 1.0, size.1 / own.height)?);
    }
    Ok((size, grown))
}

/// What a cell says, or the grid when it says nothing.
fn place(parent: &Shape, all: Keyword, cell: &Map, own: Keyword) -> Place {
    let own = Place::read(cell.get(own));
    if own == Place::Unsaid { Place::of(parent, all) } else { own }
}

/// `child-position-delta`.
fn delta(parent: &Shape, child: &Child, cell: &Map, bounds: &Bounds, (width, height): (f64, f64)) -> Point {
    let inside = Sides::of(bounds);
    let (row, column) = (bounds[1].minus(bounds[0]), bounds[3].minus(bounds[0]));
    // `project-point`.
    let across = |point: Point| intersect(point, point.plus(column), bounds[0], bounds[1]);
    let down = |point: Point| intersect(point, point.plus(row), bounds[0], bounds[3]);
    let center = inside
        .origin
        .plus(inside.across(inside.width / 2.0))
        .plus(inside.down(inside.height / 2.0));
    let [top, right, bottom, left] = child.item.margins;
    let corner = child.bounds[0];
    let (own_x, own_y) = (across(corner), down(corner));
    let (from_x, to_x) = match place(parent, Keyword::new("layout-justify-items"), cell, Keyword::new("justify-self")) {
        Place::End => (own_x.plus(inside.across(width)), bounds[1].minus(inside.across(right))),
        Place::Center => (
            own_x.plus(inside.across(width / 2.0)),
            across(center).plus(inside.across(left / 2.0)).minus(inside.across(right / 2.0)),
        ),
        _ => (own_x, bounds[0].plus(inside.across(left))),
    };
    // At the center the margins count whole here, and by halves in the other direction.
    let (from_y, to_y) = match place(parent, kw::LAYOUT_ALIGN_ITEMS, cell, Keyword::new("align-self")) {
        Place::End => (own_y.plus(inside.down(height)), bounds[3].minus(inside.down(bottom))),
        Place::Center => (
            own_y.plus(inside.down(height / 2.0)),
            down(center).plus(inside.down(top)).minus(inside.down(bottom)),
        ),
        _ => (own_y, bounds[0].plus(inside.down(top))),
    };
    Point::new(0.0, 0.0).plus(to_x.minus(from_x)).plus(to_y.minus(from_y))
}
