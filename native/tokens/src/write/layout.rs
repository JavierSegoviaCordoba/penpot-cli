// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The gap and the padding of a board with a layout, and the margin of what is inside: `update-layout-gap`, `update-layout-padding` and
//! `update-layout-item-margin`, with `update-layout` of frontend/src/app/main/data/workspace/shape_layout.cljs.

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::component::has_any_layout;
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::refused::Result;
use penpot_sync_engine::value::{Shape, Value};

use super::action::Action;
use super::edit::{from_map, map_of, put};
use super::page::Page;
use crate::order::Attributes;

/// `update-shape-layout`: the sides that are given change, and a padding always has its four.
fn patch(shape: &mut Shape, attribute: Keyword, sides: &[Keyword], value: f64) -> bool {
    let mut map = map_of(&shape.get(attribute));
    sides.iter().for_each(|side| map.set(*side, value));
    let changed = put(shape, attribute, from_map(map));
    let Value::Map(padding) = shape.get(kw::LAYOUT_PADDING) else {
        return changed;
    };
    let mut padding = padding.as_ref().clone();
    for side in Action::Padding.attributes() {
        if padding.get(side).is_nil() {
            padding.set(side, 0.0);
        }
    }
    put(shape, kw::LAYOUT_PADDING, from_map(padding)) || changed
}

fn write(page: &mut Page, ids: Vec<Uuid>, attribute: Keyword, sides: &[Keyword], value: f64) -> Result<()> {
    page.edit(&ids, |shape| Ok(patch(shape, attribute, sides, value)))?;
    page.lay_out_later(&ids);
    Ok(())
}

fn with_layout(page: &Page, ids: &[Uuid]) -> Vec<Uuid> {
    let has_layout = |id: &&Uuid| page.before.get(**id).is_some_and(|shape| is_laid_out(shape));
    ids.iter().filter(has_layout).copied().collect()
}

fn is_laid_out(shape: &Shape) -> bool {
    shape.kind() == Some(kw::FRAME) && has_any_layout(shape)
}

pub fn gap(page: &mut Page, value: Option<f64>, ids: &[Uuid], attributes: &Attributes) -> Result<()> {
    let Some(value) = value else { return Ok(()) };
    let sides = attributes.split(&Action::Gap.attributes()).0.walk();
    write(page, with_layout(page, ids), kw::LAYOUT_GAP, &sides, value.max(0.0))
}

/// Every attribute of the group goes in the padding, also the ones that are of something else.
pub fn padding(page: &mut Page, value: Option<f64>, ids: &[Uuid], attributes: &Attributes) -> Result<()> {
    let Some(value) = value else { return Ok(()) };
    write(page, with_layout(page, ids), kw::LAYOUT_PADDING, &attributes.walk(), value.max(0.0))
}

/// As the padding, every attribute of the group goes in. The parent is looked for in the page that is open.
pub fn margin(page: &mut Page, value: Option<f64>, ids: &[Uuid], attributes: &Attributes) -> Result<()> {
    let Some(value) = value else { return Ok(()) };
    let parent = |objects: &Objects, id: Uuid| page.before.get(id)?.parent_id().and_then(|parent| objects.get(parent).cloned());
    let inside = |id: &&Uuid| parent(page.current, **id).is_some_and(|parent| is_laid_out(&parent));
    let ids: Vec<Uuid> = ids.iter().filter(inside).copied().collect();
    write(page, ids, kw::LAYOUT_ITEM_MARGIN, &attributes.walk(), value)
}
