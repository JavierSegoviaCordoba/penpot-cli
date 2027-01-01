// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Who is inside of whom, from `app.common.files.helpers`.

use std::sync::Arc;

use rustc_hash::FxHashSet;

use super::Objects;
use crate::cljs::{Keyword, Uuid, kw};
use crate::value::Shape;

/// `root?`.
pub fn is_root(shape: &Shape) -> bool {
    shape.id() == Uuid::ZERO && is_kind(shape, kw::FRAME)
}

pub fn is_kind(shape: &Shape, kind: Keyword) -> bool {
    shape.kind() == Some(kind)
}

/// `get-parent-ids`: from the nearest one to the root of the page.
pub fn parent_ids(objects: &Objects, id: Uuid) -> Vec<Uuid> {
    let mut parents = Vec::new();
    let mut id = id;
    while let Some(parent) = objects.get(id).and_then(|shape| shape.parent_id())
        && parent != id
    {
        parents.push(parent);
        id = parent;
    }
    parents
}

/// `get-parents-with-self`, without the ones that are not in the page.
pub fn with_parents(objects: &Objects, id: Uuid) -> impl Iterator<Item = &Arc<Shape>> {
    std::iter::once(id).chain(parent_ids(objects, id)).filter_map(|id| objects.get(id))
}

/// `get-children-ids`: the children of a layer and then, for each one, the ones inside of it.
pub fn children_ids(objects: &Objects, id: Uuid) -> Vec<Uuid> {
    fn collect(objects: &Objects, id: Uuid, above: &mut FxHashSet<Uuid>, found: &mut Vec<Uuid>) {
        if !above.insert(id) {
            return;
        }
        let children = objects.get(id).map(|shape| shape.children()).unwrap_or_default();
        found.extend(children);
        for child in children {
            collect(objects, *child, above, found);
        }
        above.remove(&id);
    }
    let mut found = Vec::new();
    collect(objects, id, &mut FxHashSet::default(), &mut found);
    found
}

/// `get-children-ids-with-self`.
pub fn with_children_ids(objects: &Objects, id: Uuid) -> Vec<Uuid> {
    let mut ids = vec![id];
    ids.extend(children_ids(objects, id));
    ids
}

/// `get-position-on-parent`.
pub fn position_on_parent(objects: &Objects, id: Uuid) -> Option<usize> {
    let parent = objects.get(objects.get(id)?.parent_id()?)?;
    parent.children().iter().position(|child| *child == id)
}

/// `get-child`: a layer, if it is the one of `id` or is inside of it.
pub fn child(objects: &Objects, id: Uuid, wanted: Uuid) -> Option<&Arc<Shape>> {
    if climbs_to(objects, wanted, id) {
        return objects.get(wanted);
    }
    // The links upwards say no. Only the lists of children are the answer, and a broken file can have both different.
    (id == wanted || children_ids(objects, id).contains(&wanted))
        .then(|| objects.get(wanted))
        .flatten()
}

/// Whether going up from a layer, each one being in the list of its parent, there is this other one.
fn climbs_to(objects: &Objects, from: Uuid, to: Uuid) -> bool {
    let mut id = from;
    while id != to {
        let Some(parent) = objects.get(id).and_then(|shape| shape.parent_id()).filter(|parent| *parent != id) else {
            return false;
        };
        if !objects.get(parent).is_some_and(|parent| parent.children().contains(&id)) {
            return false;
        }
        id = parent;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value::Value;

    /// The children of each layer, by number. The root of the page is 0.
    fn page(children: &[(u64, &[u64])]) -> Objects {
        let id = |n| if n == 0 { Uuid::ZERO } else { Uuid::numbered(n) };
        let mut objects = Objects::default();
        for (n, inside) in children {
            let parent = children.iter().find(|(_, inside)| inside.contains(n)).map_or(0, |(parent, _)| *parent);
            let inside = Value::vector(inside.iter().map(|n| id(*n).into()).collect());
            let attributes = [(kw::ID, id(*n).into()), (kw::PARENT_ID, id(parent).into()), (kw::SHAPES, inside)];
            objects.set(id(*n), attributes.into_iter().collect::<Shape>());
        }
        objects
    }

    fn numbers(ids: &[u64]) -> Vec<Uuid> {
        ids.iter().map(|n| Uuid::numbered(*n)).collect()
    }

    #[test]
    fn up_and_down() {
        let page = page(&[(0, &[1, 5]), (1, &[2, 3]), (2, &[4]), (3, &[]), (4, &[]), (5, &[])]);
        assert_eq!(parent_ids(&page, Uuid::numbered(4)), [Uuid::numbered(2), Uuid::numbered(1), Uuid::ZERO]);
        assert_eq!(children_ids(&page, Uuid::ZERO), numbers(&[1, 5, 2, 3, 4]));
        assert_eq!(position_on_parent(&page, Uuid::numbered(3)), Some(1));
        assert!(child(&page, Uuid::numbered(1), Uuid::numbered(4)).is_some());
        assert!(child(&page, Uuid::numbered(1), Uuid::numbered(5)).is_none());
        assert!(child(&page, Uuid::numbered(1), Uuid::numbered(1)).is_some());
    }

    #[test]
    fn a_loop_ends() {
        let page = page(&[(1, &[2]), (2, &[1])]);
        assert_eq!(children_ids(&page, Uuid::numbered(1)), numbers(&[2, 1]));
    }
}
