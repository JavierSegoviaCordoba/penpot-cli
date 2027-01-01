// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The layers of a page or of a deleted component. What is read stays as it is, shared by everybody, and only what changes is kept apart.

use std::sync::Arc;

use rustc_hash::FxHashMap;

use crate::cljs::{Uuid, hash::walk_order};
use crate::refused::{Refused, Result};
use crate::value::{Map, Shape, Value};

/// `None` is a layer that was deleted.
type Changed = FxHashMap<Uuid, Option<Arc<Shape>>>;

const MOST_LEVELS: usize = 2_000;

#[derive(Clone, Debug, Default)]
pub struct Objects {
    read: Arc<Map>,
    /// What changed in the file since then, before whatever is being worked out now.
    settled: Arc<Changed>,
    /// What had changed when the last snapshot was taken.
    before: Arc<Changed>,
    /// What changed after it.
    recent: Changed,
}

impl Objects {
    pub fn new(read: Arc<Map>) -> Result<Self> {
        let is_layer = |(key, value): &(Value, Value)| matches!((key, value), (Value::Uuid(_), Value::Shape(_)));
        if !read.iter().all(is_layer) {
            return Err(Refused::new("the layers of a page are not a map from ids to layers"));
        }
        let objects = Self { read, ..Self::default() };
        match objects
            .read
            .iter()
            .any(|(id, _)| id.as_uuid().is_some_and(|id| objects.is_inside_of_itself(id)))
        {
            true => Err(Refused::new("a layer of a page is inside of itself")),
            false => Ok(objects),
        }
    }

    /// Going up from it would never end. A design is never this deep.
    fn is_inside_of_itself(&self, id: Uuid) -> bool {
        let mut up = id;
        for _ in 0..MOST_LEVELS {
            match self.get(up).and_then(|shape| shape.parent_id()) {
                Some(parent) if parent != up => up = parent,
                _ => return false,
            }
        }
        true
    }

    pub fn get(&self, id: Uuid) -> Option<&Arc<Shape>> {
        if let Some(changed) = self.changed_layer(id) {
            return changed.as_ref();
        }
        match self.read.get(id) {
            Value::Shape(shape) => Some(shape),
            _ => None,
        }
    }

    fn changed_layer(&self, id: Uuid) -> Option<&Option<Arc<Shape>>> {
        let changes = [&self.recent, self.before.as_ref(), self.settled.as_ref()];
        changes
            .into_iter()
            .filter(|changes| !changes.is_empty())
            .find_map(|changes| changes.get(&id))
    }

    pub fn contains(&self, id: Uuid) -> bool {
        self.get(id).is_some()
    }

    pub fn set(&mut self, id: Uuid, shape: impl Into<Arc<Shape>>) {
        self.recent.insert(id, Some(shape.into()));
    }

    pub fn remove(&mut self, id: Uuid) {
        self.recent.insert(id, None);
    }

    /// Changes a layer in its place. Nothing happens when it is not there.
    pub fn update(&mut self, id: Uuid, change: impl FnOnce(&mut Shape)) {
        if let Some(shape) = self.get(id) {
            let mut shape = shape.clone();
            change(Arc::make_mut(&mut shape));
            self.set(id, shape);
        }
    }

    /// The layers as they are now, whatever changes here after it. It costs little while the one before is no longer used.
    pub fn snapshot(&mut self) -> Self {
        if !self.recent.is_empty() {
            Arc::make_mut(&mut self.before).extend(self.recent.drain());
        }
        self.clone()
    }

    /// The ids of the layers that were written since the last time it was settled, also when they are as they were.
    pub fn unsettled(&self) -> impl Iterator<Item = Uuid> + '_ {
        let before = self.before.keys().filter(|id| !self.recent.contains_key(id));
        before.chain(self.recent.keys()).copied()
    }

    /// Makes what changed a part of the file, so that what is worked out from here on does not pay for it. It is called after each change.
    pub fn settle(&mut self) {
        let before = std::mem::take(&mut self.before);
        let settled = Arc::make_mut(&mut self.settled);
        settled.extend(before.iter().map(|(id, shape)| (*id, shape.clone())));
        settled.extend(self.recent.drain());
        // In a small page the order is the one in which the layers came, so they have to be put in it one by one.
        if !self.read.is_hashed() {
            *self = Self {
                read: self.to_map(),
                ..Self::default()
            };
        }
    }

    /// Whether the order of the layers comes from their ids, and not from when each one was added.
    pub fn is_hashed(&self) -> bool {
        self.read.is_hashed()
    }

    /// Every layer, the ones that were read first.
    pub fn ids(&self) -> impl Iterator<Item = Uuid> + '_ {
        let read = self.read.iter().filter_map(|(id, _)| id.as_uuid()).filter(|id| self.contains(*id));
        read.chain(self.added())
    }

    fn added(&self) -> impl Iterator<Item = Uuid> + '_ {
        self.changed().filter(|id| self.contains(*id) && self.read.get(*id).is_nil())
    }

    /// What puts the layers in the order of `vals` of ClojureScript.
    pub fn place(&self, id: Uuid) -> u64 {
        if self.read.is_hashed() {
            return walk_order(id.hash_code());
        }
        let place = self.read.iter().position(|(key, _)| key.as_uuid() == Some(id));
        place.unwrap_or(self.read.len()) as u64
    }

    /// The ids of the layers that are not as they were read.
    pub fn changed(&self) -> impl Iterator<Item = Uuid> + '_ {
        let before = self.before.keys().filter(|id| !self.recent.contains_key(id));
        let newer = |id: &&Uuid| self.recent.contains_key(id) || self.before.contains_key(id);
        let settled = self.settled.keys().filter(move |id| !newer(id));
        settled.chain(before).chain(self.recent.keys()).copied()
    }

    /// The map of the file, with what changed in it.
    pub fn to_map(&self) -> Arc<Map> {
        if self.changed().next().is_none() {
            return self.read.clone();
        }
        let kept = self
            .read
            .iter()
            .filter_map(|(id, _)| Some((id.clone(), Value::Shape(self.get(id.as_uuid()?)?.clone()))));
        let mut map: Map = kept.collect();
        let mut added: Vec<Uuid> = self.added().collect();
        added.sort_unstable_by_key(|id| id.as_u128());
        for id in added {
            if let Some(shape) = self.get(id) {
                map.insert(id.into(), Value::Shape(shape.clone()));
            }
        }
        map.shrink();
        Arc::new(map)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cljs::kw;

    fn layer(n: u64, name: &str) -> Shape {
        [(kw::ID, Value::from(Uuid::numbered(n))), (kw::NAME, Value::from(name))]
            .into_iter()
            .collect()
    }

    fn three() -> Objects {
        let entry = |n| (Value::from(Uuid::numbered(n)), Value::Shape(Arc::new(layer(n, "read"))));
        Objects::new(Arc::new((1..=3).map(entry).collect())).unwrap()
    }

    fn name(objects: &Objects, n: u64) -> Option<String> {
        objects
            .get(Uuid::numbered(n))
            .map(|shape| shape.get(kw::NAME).as_text().unwrap().to_owned())
    }

    #[test]
    fn a_snapshot_does_not_see_what_comes_after() {
        let mut objects = three();
        objects.update(Uuid::numbered(1), |shape| shape.set(kw::NAME, "first"));
        let snapshot = objects.snapshot();
        objects.update(Uuid::numbered(1), |shape| shape.set(kw::NAME, "second"));
        objects.remove(Uuid::numbered(2));
        assert_eq!(name(&snapshot, 1).as_deref(), Some("first"));
        assert_eq!(name(&snapshot, 2).as_deref(), Some("read"));
        assert_eq!(name(&objects, 1).as_deref(), Some("second"));
        assert_eq!(name(&objects, 2), None);
    }

    #[test]
    fn the_map_of_the_file() {
        let mut objects = three();
        assert!(Arc::ptr_eq(&objects.to_map(), &objects.read));
        objects.remove(Uuid::numbered(2));
        objects.set(Uuid::numbered(9), layer(9, "added"));
        objects.set(Uuid::numbered(8), layer(8, "added and deleted"));
        objects.remove(Uuid::numbered(8));
        let map = objects.to_map();
        let ids: Vec<_> = map.iter().map(|(id, _)| id.as_uuid().unwrap()).collect();
        assert_eq!(ids, [1, 3, 9].map(Uuid::numbered));
        assert_eq!(objects.ids().collect::<Vec<_>>(), [1, 3, 9].map(Uuid::numbered));
    }

    #[test]
    fn a_small_page_remembers_the_order_in_which_its_layers_came() {
        let mut objects = three();
        for n in [9, 7] {
            objects.set(Uuid::numbered(n), layer(n, "added"));
            objects.settle();
        }
        objects.remove(Uuid::numbered(1));
        objects.settle();
        let mut ids: Vec<_> = objects.ids().collect();
        ids.sort_by_key(|id| objects.place(*id));
        assert_eq!(ids, [2, 3, 9, 7].map(Uuid::numbered));
    }

    #[test]
    fn what_is_settled_is_seen_under_what_is_new() {
        let layers = |n| (Value::from(Uuid::numbered(n)), Value::Shape(Arc::new(layer(n, "read"))));
        let mut objects = Objects::new(Arc::new((1..=20).map(layers).collect())).unwrap();
        objects.set(Uuid::numbered(30), layer(30, "added"));
        objects.remove(Uuid::numbered(1));
        objects.settle();
        objects.update(Uuid::numbered(30), |shape| shape.set(kw::NAME, "again"));
        assert_eq!(name(&objects, 30).as_deref(), Some("again"));
        assert_eq!(name(&objects, 1), None);
        assert_eq!(objects.changed().count(), 2);
        assert_eq!(objects.ids().count(), 20);
    }

    #[test]
    fn a_loop_is_refused() {
        let inside = |n: u64, parent: u64| {
            let shape: Shape = [(kw::PARENT_ID, Value::from(Uuid::numbered(parent)))].into_iter().collect();
            (Value::from(Uuid::numbered(n)), Value::Shape(Arc::new(shape)))
        };
        assert!(Objects::new(Arc::new([inside(1, 1), inside(2, 1)].into_iter().collect())).is_ok());
        assert!(Objects::new(Arc::new([inside(1, 2), inside(2, 1)].into_iter().collect())).is_err());
    }

    #[test]
    fn what_is_not_a_layer_is_refused() {
        assert!(Objects::new(Arc::new([(Value::from("a"), Value::Nil)].into_iter().collect())).is_err());
    }
}
