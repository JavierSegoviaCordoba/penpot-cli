// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The layers of a page or of a deleted component. What is read stays as it is, shared by everybody, and only what changes is kept apart.

use std::sync::Arc;

use rustc_hash::FxHashMap;

use crate::cljs::Uuid;
use crate::refused::{Refused, Result};
use crate::value::{Map, Shape, Value};

/// `None` is a layer that was deleted.
type Changed = FxHashMap<Uuid, Option<Arc<Shape>>>;

const MOST_LEVELS: usize = 2_000;

#[derive(Clone, Debug, Default)]
pub struct Objects {
    read: Arc<Map>,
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
        if let Some(changed) = self.recent.get(&id).or_else(|| self.before.get(&id)) {
            return changed.as_ref();
        }
        match self.read.get(id) {
            Value::Shape(shape) => Some(shape),
            _ => None,
        }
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

    /// The layers that were read, in the order of `vals` of ClojureScript, as they are now. The ones that were added are not here.
    pub fn in_order(&self) -> Result<Vec<&Arc<Shape>>> {
        let entries = self
            .read
            .walk()
            .ok_or_else(|| Refused::new("the order of the layers of a page is not known"))?;
        Ok(entries.into_iter().filter_map(|(id, _)| self.get(id.as_uuid()?)).collect())
    }

    /// The ids of the layers that are not as they were read.
    pub fn changed(&self) -> impl Iterator<Item = Uuid> + '_ {
        let before = self.before.keys().filter(|id| !self.recent.contains_key(id));
        before.chain(self.recent.keys()).copied()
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
        let mut added: Vec<Uuid> = self.changed().filter(|id| self.contains(*id) && self.read.get(*id).is_nil()).collect();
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
        assert_eq!(objects.in_order().unwrap().len(), 2);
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
