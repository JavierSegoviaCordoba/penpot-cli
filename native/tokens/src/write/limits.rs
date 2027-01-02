// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `update-layout-sizing-limits`, with `update-layout-child` of frontend/src/app/main/data/workspace/shape_layout.cljs: the least and the most that a
//! layer can measure. Penpot also takes the chance to make fixed what fills a parent that adapts to it.

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::component::{has_layout, is_absolute};
use penpot_sync_engine::grid::assign;
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::refused::Result;
use penpot_sync_engine::value::Shape;

use super::action::Action;
use super::edit::put;
use super::page::Page;
use crate::order::Attributes;

fn is_sized(shape: &Shape, side: Keyword, how: &str) -> bool {
    shape.get(side).as_keyword().is_some_and(|sizing| sizing.name() == how)
}

/// `row`, `column` and the same in reverse. A grid has none, also when it keeps the one of the flex layout that it had before.
fn direction(parent: &Shape) -> &'static str {
    match parent.get(kw::LAYOUT_FLEX_DIR).as_keyword() {
        Some(direction) if !has_layout(parent, kw::GRID) => direction.name(),
        _ => "",
    }
}

/// The sides of `parent`, which adapts to what it has, that nothing can fill.
fn cannot_fill(objects: &Objects, parent: &Shape) -> [bool; 2] {
    let (direction, grid) = (direction(parent), has_layout(parent, kw::GRID));
    let children: Vec<_> = parent.children().iter().filter_map(|id| objects.get(*id)).collect();
    let children = children.iter().filter(|child| !is_absolute(child));
    let fills = |side: Keyword| children.clone().map(move |child| is_sized(child, side, "fill"));
    let sides = [(kw::LAYOUT_ITEM_H_SIZING, "column"), (kw::LAYOUT_ITEM_V_SIZING, "row")];
    sides.map(|(side, across)| {
        if !is_sized(parent, side, "auto") || (direction.is_empty() && !grid) {
            return false;
        }
        // Across the direction every child has to fill it; along it and in a grid, one is enough.
        if direction.starts_with(across) {
            fills(side).all(|fill| fill)
        } else {
            fills(side).any(|fill| fill)
        }
    })
}

fn fix(shape: &mut Shape, side: Keyword) -> bool {
    put(shape, side, Keyword::new("fix").into())
}

pub fn write(page: &mut Page, value: Option<f64>, ids: &[Uuid], attributes: &Attributes) -> Result<()> {
    let Some(value) = value else { return Ok(()) };
    let limits = attributes.split(&Action::Limits.attributes()).0.walk();
    page.edit(ids, |shape| {
        let mut changed = false;
        for limit in &limits {
            changed |= put(shape, *limit, value.max(0.0).into());
        }
        Ok(changed)
    })?;
    let sides = [kw::LAYOUT_ITEM_H_SIZING, kw::LAYOUT_ITEM_V_SIZING];
    let before = page.before.clone();
    for id in ids {
        let Some(parent) = before.get(*id) else { continue };
        let [all_width, all_height] = cannot_fill(&before, parent);
        // Along the direction and in a grid only the children that fill it change; across, all of them.
        let across = direction(parent);
        page.edit(parent.children(), |child| {
            let mut changed = false;
            for (side, fixed, all) in [
                (sides[0], all_width, across.starts_with("column")),
                (sides[1], all_height, across.starts_with("row")),
            ] {
                if fixed && (all || is_sized(child, side, "fill")) {
                    changed |= fix(child, side);
                }
            }
            Ok(changed)
        })?;
    }
    for id in ids {
        let Some(parent) = before.get(*id).and_then(|shape| shape.parent_id()) else {
            continue;
        };
        let Some(now) = page.objects.get(parent).cloned() else { continue };
        let (fixed, objects) = (cannot_fill(page.objects, &now), page.objects.clone());
        page.edit(&[parent], |parent| {
            let sides = sides.iter().zip(fixed).filter(|(_, fixed)| *fixed);
            let changed = sides.fold(false, |changed, (side, _)| fix(parent, *side) || changed);
            if !has_layout(parent, kw::GRID) {
                return Ok(changed);
            }
            let cells = parent.get(kw::LAYOUT_GRID_CELLS);
            assign(parent, &objects)?;
            Ok(changed || parent.get(kw::LAYOUT_GRID_CELLS) != cells)
        })?;
    }
    page.lay_out_later(ids);
    Ok(())
}
