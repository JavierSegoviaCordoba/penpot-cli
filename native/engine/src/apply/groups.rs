// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Measures again the groups above the layers that changed: `:reg-objects`.

use super::boolean;
use crate::cljs::{Uuid, kw};
use crate::geom::{update_group, update_mask};
use crate::model::Objects;
use crate::model::tree::{is_kind, parent_ids};
use crate::refused::{Refused, Result};
use crate::value::Shape;

pub fn measure(objects: &mut Objects, shapes: &[Uuid]) -> Result<()> {
    for id in groups_of(objects, shapes) {
        let measured = objects.get(id).map(|group| measured(objects, group)).transpose()?.flatten();
        measured.into_iter().for_each(|group| objects.set(id, group));
    }
    Ok(())
}

/// The groups among some layers and what is above them, each one before the ones that it is in.
pub fn groups_of(objects: &Objects, shapes: &[Uuid]) -> Vec<Uuid> {
    let mut groups: Vec<(Uuid, usize)> = Vec::new();
    for id in shapes {
        for id in std::iter::once(*id).chain(parent_ids(objects, *id)) {
            let is_group = objects.get(id).is_some_and(|shape| is_kind(shape, kw::GROUP) || is_kind(shape, kw::BOOL));
            if is_group && !groups.iter().any(|(found, _)| *found == id) {
                groups.push((id, parent_ids(objects, id).len()));
            }
        }
    }
    groups.sort_by_key(|(_, depth)| std::cmp::Reverse(*depth));
    groups.into_iter().map(|(id, _)| id).collect()
}

/// `update-group`. Nil when it has nothing inside.
pub fn measured(objects: &Objects, group: &Shape) -> Result<Option<Shape>> {
    if group.children().is_empty() {
        return Ok(None);
    }
    let children: Vec<_> = group.children().iter().filter_map(|child| objects.get(*child).cloned()).collect();
    let mut measured = group.clone();
    if is_kind(group, kw::BOOL) {
        boolean::draw(&mut measured, &children)?;
    } else if group.has(kw::MASKED_GROUP) {
        let mask = group.children().first().and_then(|first| objects.get(*first));
        let mask = mask.ok_or_else(|| Refused::new("the first layer of a mask is not in the page"))?;
        update_mask(&mut measured, mask)?;
    } else {
        update_group(&mut measured, &children)?;
    }
    Ok(Some(measured))
}
