// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `app.common.geom.bounds-map`: the corners that each layer has while its modifiers are worked out. Each corner is worked out when
//! somebody asks for it, as in Penpot, so a layer that cannot be measured is only a fault if it is needed.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::reflow::children_of;
use crate::cljs::{Uuid, kw};
use crate::geom::{Bounds, Modifiers, Tree, bounds_of, in_parent, transform_bounds};
use crate::model::Objects;
use crate::model::tree::is_kind;
use crate::refused::{Refused, Result};
use crate::value::{Point, Shape};

/// The layers that changed since the map before, with what each one moves.
#[derive(Default)]
struct Level {
    below: Option<Rc<Level>>,
    changed: FxHashMap<Uuid, Modifiers>,
    known: RefCell<FxHashMap<Uuid, Result<Bounds>>>,
}

#[derive(Clone)]
pub struct BoundsMap<'a> {
    objects: &'a Objects,
    top: Rc<Level>,
}

impl<'a> BoundsMap<'a> {
    /// `objects->bounds-map`.
    pub fn new(objects: &'a Objects) -> Self {
        Self { objects, top: Rc::default() }
    }

    pub fn objects(&self) -> &'a Objects {
        self.objects
    }

    /// `transform-bounds-map`, with the layers of the tree and the groups where they are.
    pub fn transform(&self, tree: &Tree) -> Self {
        let mut ids: FxHashSet<Uuid> = tree.keys().copied().collect();
        for id in tree.keys() {
            let mut shape = self.objects.get(*id);
            while let Some(parent) = shape.and_then(|shape| self.parent(shape)).filter(|parent| is_group_like(parent)) {
                ids.insert(parent.id());
                shape = Some(parent);
            }
        }
        self.transform_only(tree, ids)
    }

    /// The same with the ids given.
    pub fn transform_only(&self, tree: &Tree, ids: impl IntoIterator<Item = Uuid>) -> Self {
        let modifiers = |id: Uuid| (id, tree.get(&id).cloned().unwrap_or_default());
        let level = Level {
            below: Some(self.top.clone()),
            changed: ids.into_iter().filter(|id| *id != Uuid::ZERO).map(modifiers).collect(),
            known: RefCell::default(),
        };
        Self {
            objects: self.objects,
            top: Rc::new(level),
        }
    }

    fn parent(&self, shape: &Shape) -> Option<&'a Arc<Shape>> {
        let parent = shape.parent_id().filter(|parent| *parent != shape.id())?;
        self.objects.get(parent)
    }

    pub fn get(&self, id: Uuid) -> Result<Bounds> {
        self.at(&self.top, id)
    }

    /// From the last map where the layer changed. Only that map and the one that is asked keep the answer: with one map for each board that takes
    /// the size of what it has inside, keeping it in all of them would be most of the memory of an update.
    fn at(&self, level: &Level, id: Uuid) -> Result<Bounds> {
        let mut from = level;
        let found = loop {
            if let Some(known) = from.known.borrow().get(&id) {
                break known.clone();
            }
            match &from.below {
                Some(below) if !from.changed.contains_key(&id) => from = below,
                _ => break self.find(from, id),
            }
        };
        for keeps in [from, level] {
            keeps.known.borrow_mut().insert(id, found.clone());
        }
        found
    }

    /// In a map where the layer changed, or in the first one.
    fn find(&self, level: &Level, id: Uuid) -> Result<Bounds> {
        match level.below.as_deref().zip(level.changed.get(&id)) {
            Some((below, modifiers)) => self.create(level, self.at(below, id)?, modifiers, id),
            None => {
                let shape = self.objects.get(id);
                bounds_of(shape.ok_or_else(|| Refused::new("a layer that is not there has no corners"))?)
            }
        }
    }

    /// `create-bounds`. A group is the box around its layers, which are measured in this same map.
    fn create(&self, level: &Level, before: Bounds, modifiers: &Modifiers, id: Uuid) -> Result<Bounds> {
        let now = if modifiers.is_empty() {
            before
        } else {
            transform_bounds(&before, modifiers)
        };
        let Some(group) = self.objects.get(id).filter(|shape| is_kind(shape, kw::GROUP)) else {
            return Ok(now);
        };
        let shown = if group.has(kw::MASKED_GROUP) { 1 } else { usize::MAX };
        let mut points: Vec<Point> = Vec::new();
        for child in children_of(self.objects, group).take(shown) {
            points.extend(self.at(level, child.id())?);
        }
        Ok(in_parent(&points, &now))
    }
}

/// `group-like-shape?`.
fn is_group_like(shape: &Shape) -> bool {
    let svg = shape.kind().is_some_and(|kind| kind.name() == "svg-raw") && !shape.children().is_empty();
    is_kind(shape, kw::GROUP) || is_kind(shape, kw::BOOL) || svg
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_map_over_many_keeps_nothing_in_the_ones_between() {
        let (objects, id) = (Objects::default(), Uuid::numbered(1));
        let one = BoundsMap::new(&objects);
        let other = one.transform_only(&Tree::default(), []);
        let last = other.transform_only(&Tree::default(), []);
        last.top
            .below
            .as_ref()
            .unwrap()
            .below
            .as_ref()
            .unwrap()
            .known
            .borrow_mut()
            .insert(id, Ok(Bounds::default()));
        assert!(last.get(id).is_ok());
        assert!(other.top.known.borrow().is_empty());
        assert_eq!(last.top.known.borrow().len(), 1);
    }
}
