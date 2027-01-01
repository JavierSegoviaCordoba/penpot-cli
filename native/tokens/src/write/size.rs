// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `update-shape-dimensions`, with `update-dimensions` of frontend/src/app/main/data/workspace/transforms.cljs. What follows the new size is laid out here
//! because Penpot does, with the layers as they are at that moment.

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::flex::follow;
use penpot_sync_engine::geom::number::close;
use penpot_sync_engine::geom::{Modifiers, Tree, add_modifiers};
use penpot_sync_engine::refused::{Refused, Result};
use penpot_sync_engine::value::Shape;

use super::edit::put;
use super::page::Page;
use crate::order::Attributes;

pub fn write(page: &mut Page, value: Option<f64>, ids: &[Uuid], attributes: &Attributes) -> Result<()> {
    let Some(value) = value else { return Ok(()) };
    for side in [kw::WIDTH, kw::HEIGHT] {
        if attributes.has(side) {
            resize(page, ids, side, value)?;
        }
    }
    Ok(())
}

fn resize(page: &mut Page, ids: &[Uuid], side: Keyword, value: f64) -> Result<()> {
    let value = if value.abs() < 0.01 { 0.01 } else { value };
    let mut tree = Tree::default();
    for id in ids {
        let Some(shape) = page.objects.get(*id) else { continue };
        add_modifiers(&mut tree, *id, &modifiers(shape, side, value)?);
    }
    let tree = follow(page.objects, tree)?;
    let moved: Vec<Uuid> = tree.keys().copied().filter(|id| *id != Uuid::ZERO).collect();
    page.edit(&moved, |shape| {
        let before = shape.clone();
        tree[&shape.id()].apply(shape)?;
        let grows = ids.contains(&shape.id()) && shape.kind() == Some(kw::TEXT);
        if grows {
            let grow_type = grow_type(&before, side, value)?;
            put(shape, kw::GROW_TYPE, grow_type.into());
        }
        Ok(differs(&before, shape))
    })?;
    page.measure(&moved)
}

/// `change-dimensions-modifiers`
fn modifiers(shape: &Shape, side: Keyword, value: f64) -> Result<Modifiers> {
    let proportion = shape.get(kw::PROPORTION_LOCK).truthy().then(|| shape.get(kw::PROPORTION).as_number());
    let other = match proportion {
        None => None,
        Some(None) => return Err(Refused::new("a layer keeps a proportion that is not written")),
        Some(Some(proportion)) if side == kw::WIDTH => Some(value / proportion),
        Some(Some(proportion)) => Some(value * proportion),
    };
    if side == kw::WIDTH {
        Modifiers::change_size(shape, Some(value), other)
    } else {
        Modifiers::change_size(shape, other, Some(value))
    }
}

/// `next-grow-type`: a text whose size is given no longer takes the one of its words.
fn grow_type(shape: &Shape, side: Keyword, value: f64) -> Result<Option<Keyword>> {
    let size = shape.selrect().ok_or_else(|| Refused::new("a text has no size"))?;
    let now = shape.get(kw::GROW_TYPE).as_keyword();
    let same = |length: f64| close(value / length, 1.0);
    Ok(match now.map(Keyword::name) {
        Some("auto-width" | "auto-height") if side == kw::HEIGHT && !same(size.height) => Some(Keyword::new("fixed")),
        Some("auto-width") if side == kw::WIDTH && !same(size.width) => Some(Keyword::new("auto-height")),
        _ => now,
    })
}

fn differs(before: &Shape, after: &Shape) -> bool {
    before.attributes() != after.attributes()
}
