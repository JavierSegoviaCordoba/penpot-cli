// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What a person had changed in the old copy goes to the new one: `generate-keep-touched` of `app.common.logic.variants`.

use std::collections::HashMap;
use std::sync::Arc;

use rustc_hash::FxHashMap;

use crate::cljs::{Uuid, kw};
use crate::component::{head_shape, parent_heads, swap_slot, touched_group};
use crate::model::tree::{position_on_parent, with_children_ids};
use crate::model::{Action, Container, Files, Objects};
use crate::refused::{Refused, Result};
use crate::sync::Changes;
use crate::sync::find::Found;
use crate::sync::follow::{ParentChange, follow_parent};
use crate::sync::place::corner;
use crate::value::{Point, Shape};

use super::outer::{Outer, Swaps, repoint};
use super::overrides::{Roots, take_overrides};
use super::paths::paths;
use super::refs::{main_inside, piece_of_slot, remote, touched_of_chain};
use super::related::change_slot;
use super::removing::Removing;
use super::steps::Steps;

struct Keeping<'a> {
    files: &'a Files,
    page: &'a Container,
    steps: &'a mut Steps,
}

/// The parents of the pieces that are in both.
pub fn keep_touched(steps: &mut Steps, files: &Files, page: &Container, copy: &Arc<Shape>, new: &Shape, outer: &Swaps) -> Result<Vec<Uuid>> {
    let objects = &page.objects;
    let Some(base) = remote(files, objects, copy) else {
        return Err(Refused::new("the component of a copy that is swapped is not there"));
    };
    let new_layers: HashMap<String, Arc<Shape>> = paths(&steps.objects, new.id()).into_iter().collect();
    let old_paths: FxHashMap<Uuid, String> = paths(base.objects, base.shape.id())
        .into_iter()
        .map(|(path, layer)| (layer.id(), path))
        .collect();
    let mut parents = Vec::new();
    let mut keeping = Keeping { files, page, steps };
    for id in with_children_ids(objects, copy.id()) {
        let Some(shape) = objects.get(id) else { continue };
        let found = Found { shape, objects };
        let groups = touched_of_chain(files, found, None, false);
        let of_outer = outer.get(&id).copied();
        let is_touched = groups.items().is_some_and(|groups| !groups.is_empty());
        if !(is_touched || of_outer.is_some()) || inside_swapped(objects, shape, copy.id(), outer) {
            continue;
        }
        let mut old = shape.as_ref().clone();
        old.set(kw::TOUCHED, groups);
        let slot = swap_slot(&old).or(of_outer.map(|outer| outer.slot));
        let main = match slot {
            None => main_inside(files, found, base.shape.id()),
            Some(_) => None,
        };
        let main_id = match slot {
            None => main.map(|main| main.shape.id()),
            Some(slot) => keeping.piece(shape, slot, base.shape.id()),
        };
        let related = main_id.and_then(|id| old_paths.get(&id)).and_then(|path| new_layers.get(path));
        parents.extend(related.and_then(|related| related.parent_id()));
        match (slot, related) {
            (Some(slot), Some(related)) => keeping.keep_piece(shape, slot, related, main_id, of_outer)?,
            (Some(_), None) if id != copy.id() => keeping.drop_piece(shape)?,
            (None, Some(related)) => {
                let main = main.ok_or_else(|| Refused::new("a layer that is kept has no main"))?;
                let roots = Roots { old: copy, new };
                take_overrides(keeping.steps, page, related, &old, main.shape, roots)?;
            }
            _ => {}
        }
    }
    Ok(parents)
}

/// `child-of-swapped?`: it goes with the piece that it is in.
fn inside_swapped(objects: &Objects, shape: &Shape, base: Uuid, outer: &Swaps) -> bool {
    let heads = parent_heads(objects, shape);
    let heads: Vec<_> = heads.into_iter().skip_while(|head| head.id() != base).collect();
    let [_, between @ .., _] = heads.as_slice() else { return false };
    between.iter().any(|head| swap_slot(head).is_some() || outer.contains_key(&head.id()))
}

impl Keeping<'_> {
    /// The layer of the old main whose place a swapped piece has.
    fn piece(&self, shape: &Shape, slot: Uuid, base: Uuid) -> Option<Uuid> {
        let objects = &self.page.objects;
        let head = head_shape(objects, objects.get(shape.parent_id()?)?)?;
        let main = main_inside(self.files, Found { shape: head, objects }, base)?;
        piece_of_slot(self.files, main.shape, slot)
    }

    /// `move-to-root-first`: before everything else, so it does not go away with the old copy.
    fn move_to_root(&mut self, shape: &Shape) -> Result<()> {
        let mut first = Steps::new(self.page);
        first.does(Action::Move {
            parent_id: Uuid::ZERO,
            shapes: vec![shape.id()],
            index: Some(0),
            ignore_touched: false,
            allow_altering_copies: true,
        })?;
        first.concat_steps(std::mem::replace(self.steps, Steps::new(self.page)));
        *self.steps = first;
        Ok(())
    }

    fn remove(&mut self, id: Uuid, objects: Objects) -> Result<()> {
        self.steps.restart(objects);
        let removing = Removing {
            id,
            stays: &|_| false,
            keeps_mask: false,
        };
        removing.add_to(self.steps).map(drop)
    }

    /// `drop-swapped-item`: the new copy has no place for it.
    fn drop_piece(&mut self, shape: &Shape) -> Result<()> {
        self.move_to_root(shape)?;
        let objects = self.steps.objects.clone();
        self.remove(shape.id(), objects)
    }

    /// `keep-swapped-item`
    fn keep_piece(&mut self, shape: &Shape, slot: Uuid, related: &Shape, main: Option<Uuid>, outer: Option<Outer>) -> Result<()> {
        let missing = || Refused::new("a piece that was swapped has no parent");
        let objects = self.steps.objects.clone();
        let parent = related.parent_id().ok_or_else(missing)?;
        let after = objects.get(parent).ok_or_else(missing)?;
        let before = shape.parent_id().and_then(|id| self.page.objects.get(id)).ok_or_else(missing)?;
        self.move_to_root(shape)?;
        self.steps.does(Action::Move {
            parent_id: parent,
            shapes: vec![shape.id()],
            index: position_on_parent(&objects, related.id()),
            ignore_touched: false,
            allow_altering_copies: true,
        })?;
        let moves = !touched_group(shape, kw::GEOMETRY_GROUP);
        let delta = |followed: &Shape| match moves {
            true => Ok(corner(related)?.minus(corner(followed)?)),
            false => Ok(Point::new(0.0, 0.0)),
        };
        let mut follow = Changes::new(self.page);
        follow_parent(&mut follow, self.page, shape, ParentChange { before, after }, delta)?;
        self.steps.concat(follow);
        if swap_slot(shape).is_some() && main == Some(slot) {
            let slot = related.shape_ref().ok_or_else(missing)?;
            self.steps.update(&[shape.id()], false, |shape| {
                change_slot(shape, slot);
                Ok(())
            })?;
        }
        self.remove(related.id(), objects.clone())?;
        if let Some(outer) = outer {
            let mut changes = Changes::new(self.page);
            repoint(self.files, &mut changes, &self.page.objects, shape.id(), outer.level, related.shape_ref())?;
            self.steps.concat(changes);
        }
        Ok(())
    }
}
