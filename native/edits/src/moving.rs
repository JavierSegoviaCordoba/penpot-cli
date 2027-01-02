// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.
//! Layers that somebody moves, or gives another size: `update-position` and `update-dimensions`.

use anyhow::{Context, Result};
use penpot_renderer::page::{Ask, Rounding};
use penpot_sync_engine::apply::{resize_parents, settle_grids, writes_order};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::component::has_any_layout;
use penpot_sync_engine::geom::Modifiers;
use penpot_sync_engine::geom::apply_transform;
use penpot_sync_engine::geom::number::close;
use penpot_sync_engine::model::{Objects, tree};
use penpot_sync_engine::value::{Matrix, Point, Rect, Shape, ordered};

use crate::commit::By;
use crate::marked::{Way, mark};
use crate::session::Session;
use crate::still::still;
use crate::watch::Watch;

/// How many entries a map of ClojureScript keeps in the order in which they came.
const SMALL_MAP: usize = 8;
const LEAST: f64 = 0.01;

/// `next-grow-type`: a text whose box has the size of its words stops having it when somebody gives it another one.
fn next_grow_type(now: &str, by: Point) -> &str {
    match now {
        "auto-width" | "auto-height" if !close(by.y, 1.0) => "fixed",
        "auto-width" if !close(by.x, 1.0) => "auto-height",
        now => now,
    }
}

/// `change-dimensions-modifiers`: both sides that a layer has when one of them is another one.
fn new_size(layer: &Shape, now: &Rect, side: Keyword, value: f64) -> (f64, f64) {
    let value = if value.abs() < LEAST { LEAST } else { value };
    let proportion = layer.get(kw::PROPORTION).as_number().filter(|_| layer.get(kw::PROPORTION_LOCK).truthy());
    if side == kw::WIDTH {
        (value, proportion.map_or(now.height, |proportion| value / proportion))
    } else {
        (proportion.map_or(now.width, |proportion| value * proportion), value)
    }
}

/// The place of a layer as the plugins say it.
pub fn place(layer: &Shape) -> Option<Rect> {
    Rect::of_points(layer.points()?)
}

impl<W: Watch> Session<'_, W> {
    /// `resize!` of the program: a side that follows something is fixed first, or the layout would put it back.
    pub(crate) fn resize_layer(&mut self, id: Uuid, width: Option<f64>, height: Option<f64>) -> Result<()> {
        let sides = [
            (kw::WIDTH, kw::LAYOUT_ITEM_H_SIZING, width),
            (kw::HEIGHT, kw::LAYOUT_ITEM_V_SIZING, height),
        ];
        let layer = self.open.now().get(id).context("the layer is not there")?;
        let parent = layer.parent_id().and_then(|parent| self.open.now().get(parent));
        if has_any_layout(layer) || parent.is_some_and(|parent| has_any_layout(parent)) {
            let follows = |sizing: Keyword| layer.get(sizing).as_keyword().map(Keyword::name) != Some("fix");
            let given = sides.iter().filter(|(_, sizing, value)| value.is_some() && follows(*sizing));
            let fixed: Vec<Keyword> = given.map(|(_, sizing, _)| *sizing).collect();
            if !fixed.is_empty() {
                self.update(&[id], &[], |layer, _| {
                    fixed.iter().for_each(|sizing| layer.set(*sizing, Keyword::new("fix")));
                    Ok(())
                })?;
                self.lay_out_later(None, vec![id]);
            }
        }
        for (side, _, value) in sides {
            if let Some(value) = value {
                self.resize_side(id, side, value)?;
            }
        }
        Ok(())
    }

    /// `update-dimensions`
    pub(crate) fn resize_side(&mut self, id: Uuid, side: Keyword, value: f64) -> Result<()> {
        let layer = self.open.now().get(id).context("the layer is not there")?.clone();
        let now = layer.selrect().context("the layer has no size")?;
        let (width, height) = new_size(&layer, &now, side, value);
        let modifiers = Modifiers::change_size(&layer, Some(width), Some(height))?;
        if modifiers.is_empty() {
            // It is a move to where it is: Penpot writes again the places of all that is inside, and some number can lose its last digits.
            return self.move_by(id, Point::new(0.0, 0.0));
        }
        let key = kw::GROW_TYPE;
        let grow_type = layer.get(key).as_keyword().filter(|_| layer.kind() == Some(kw::TEXT));
        let other = grow_type.map(|now_is| {
            (
                now_is.name(),
                next_grow_type(now_is.name(), Point::new(width / now.width, height / now.height)),
            )
        });
        let other = other.filter(|(now, next)| now != next).map(|(_, next)| Keyword::new(next));
        let asked = [(id, Ask::Transform(modifiers.matrix()))];
        let page = self.open.page;
        let before = self.open.now().clone();
        let group = self.history.new_group();
        self.commit(By::Edit, group, |session| {
            if let Some(other) = other {
                let objects = &mut session.open.pages[page].objects;
                objects.update(id, |layer| layer.set(key, other));
                session.open.stage.update(objects)?;
            }
            let moved = session.open.stage.lay_out(&asked, Rounding::No)?;
            let ids: Vec<Uuid> = moved.iter().map(|(id, _)| *id).collect();
            session.write_moved(&before, &moved, &ids, true)
        })
    }

    /// `update-position`, in the whole page. A layer that only moves takes all that it has inside with it, and nothing is laid out.
    pub(crate) fn move_layer(&mut self, id: Uuid, x: Option<f64>, y: Option<f64>) -> Result<()> {
        let layer = self.open.now().get(id).context("the layer is not there")?;
        let now = place(layer).context("the layer has no place")?;
        let by = Point::new(x.unwrap_or(now.x) - now.x, y.unwrap_or(now.y) - now.y);
        self.move_by(id, by)
    }

    fn move_by(&mut self, id: Uuid, by: Point) -> Result<()> {
        let matrix = Matrix::translation(by);
        let before = self.open.now().clone();
        let moved: Vec<(Uuid, Matrix)> = tree::with_children_ids(&before, id).into_iter().map(|id| (id, matrix)).collect();
        let group = self.history.new_group();
        // The components do not follow a layer that only moves.
        let heard = self.heard.len();
        self.commit(By::Edit, group, |session| session.write_moved(&before, &moved, &[id], false))?;
        self.heard.truncate(heard);
        Ok(())
    }

    /// `apply-wasm-modifiers` of something that a person does. `before`: the page before it. `heads`: the ones whose groups are measured again.
    /// `settles`: whether some layer does more than move.
    fn write_moved(&mut self, before: &Objects, moved: &[(Uuid, Matrix)], heads: &[Uuid], settles: bool) -> Result<()> {
        let page = &mut self.open.pages[self.open.page];
        for (id, matrix) in moved {
            let Some(mut layer) = page.objects.get(*id).map(|layer| layer.as_ref().clone()) else {
                continue;
            };
            apply_transform(&mut layer, matrix)?;
            if layer.kind() == Some(kw::TEXT) {
                self.open.texts.insert(*id);
            }
            page.objects.set(*id, layer);
        }
        let ids: Vec<Uuid> = moved.iter().map(|(id, _)| *id).filter(|id| *id != Uuid::ZERO).collect();
        let hashed = ordered(ids.iter().copied(), ids.len() > SMALL_MAP, |id| Some(id.hash_code()));
        let still = still(before, &page.objects, &hashed.unwrap_or_else(|| ids.clone()));
        let way = Way {
            still: Some(&still),
            ..Way::default()
        };
        mark(before, &mut page.objects, &ids, way)?;
        if settles {
            settle_grids(&mut page.objects, &ids)?;
        }
        for id in &ids {
            if let (Some(before), Some(after)) = (before.get(*id), page.objects.get(*id)) {
                page.guides.follow(before, after);
            }
        }
        // Penpot does not look at the groups when nothing changed.
        let changed = |id: &Uuid| before.get(*id) != page.objects.get(*id);
        if ids.iter().any(changed) || (settles && writes_order(&page.objects, &ids)) {
            resize_parents(&mut page.objects, heads)?;
        }
        self.order.extend(&ids);
        self.open.stage.update(&self.open.pages[self.open.page].objects)
    }
}
