// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `update-shape-position`, with `update-position` of frontend/src/app/main/data/workspace/transforms.cljs. Each layer is moved on its own, from the place
//! that it had before the tokens: a layer inside of another one that moves too is moved twice.

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::flex::follow;
use penpot_sync_engine::geom::{Modifiers, Tree, add_modifiers};
use penpot_sync_engine::refused::{Refused, Result};
use penpot_sync_engine::value::{Point, Rect, Shape};

use super::page::Page;
use crate::order::Attributes;

pub fn write(page: &mut Page, value: Option<f64>, ids: &[Uuid], attributes: &Attributes) -> Result<()> {
    let Some(value) = value else { return Ok(()) };
    for id in ids {
        let Some(shape) = page.before.get(*id).cloned() else { continue };
        let board = shape.frame_id().and_then(|id| page.before.get(id));
        let delta = delta(&shape, board.map(AsRef::as_ref), value, attributes)?;
        let mut tree = Tree::default();
        add_modifiers(&mut tree, *id, &Modifiers::default().with_move(delta)?);
        let tree = follow(&page.before, tree)?;
        page.apply(&tree, |_, _| Ok(()))?;
    }
    Ok(())
}

/// `calculate-delta`: the value is counted from the board.
fn delta(shape: &Shape, board: Option<&Shape>, value: f64, attributes: &Attributes) -> Result<Point> {
    let now = shape
        .points()
        .and_then(Rect::of_points)
        .ok_or_else(|| Refused::new("a layer that takes its place from a token has no corners"))?;
    let to = |side: Keyword, now: f64| match attributes.has(side) {
        true => value + board.and_then(|board| board.get(side).as_number()).unwrap_or(0.0),
        false => now,
    };
    Ok(Point::new(to(kw::X, now.x), to(kw::Y, now.y)).minus(now.place()))
}
