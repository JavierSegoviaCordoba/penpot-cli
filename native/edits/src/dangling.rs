// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The copies of a layer that goes out of a main which stays: `propagated-copy-deletions` of `app.common.logic.shapes`.

use penpot_sync_engine::cljs::Uuid;
use penpot_sync_engine::component::is_main;
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::model::tree::{children_ids, parent_ids};
use penpot_sync_engine::value::{Value, ordered};
use penpot_tokens::order::{SMALL, of_value};
use rustc_hash::{FxHashMap, FxHashSet};

/// Each page, by its place, with the layers that go out of it: the copies of the ones that go from the main, and the copies of these.
/// `gone`: everything that goes out of `page`.
pub fn dangling_copies(pages: &[(Uuid, &Objects)], page: usize, gone: &[Uuid]) -> Vec<(usize, Vec<Uuid>)> {
    let objects = pages[page].1;
    let mut scheduled: FxHashSet<Uuid> = gone.iter().copied().collect();
    // `mutilates-main?`: the main where it was stays.
    let stays = |id: &Uuid| !scheduled.contains(id) && objects.get(*id).is_some_and(|parent| is_main(parent));
    let leaves_a_main = |id: &Uuid| parent_ids(objects, *id).iter().any(stays);
    let leaving = walk(gone.iter().copied(), |id| id.hash_code());
    let mut dangling = walk(leaving.into_iter().filter(leaves_a_main), |id| id.hash_code());
    if dangling.is_empty() {
        return Vec::new();
    }
    let copies = copies(pages);
    let mut found: Vec<(usize, Vec<Uuid>)> = Vec::new();
    while !dangling.is_empty() {
        let hits = dangling.iter().flat_map(|id| copies.get(id).into_iter().flatten().copied());
        let hits = walk(hits.filter(|(_, id)| !scheduled.contains(id)), |(page, id)| {
            of_value(&Value::vector(vec![pages[*page].0.into(), (*id).into()])).unwrap_or_default()
        });
        let inside = |(page, id): &(usize, Uuid)| children_ids(pages[*page].1, *id);
        let nested: FxHashSet<Uuid> = hits.iter().flat_map(inside).collect();
        let mut deleted = Vec::new();
        for hit in hits.iter().filter(|(_, id)| !nested.contains(id)) {
            deleted.extend(walk(inside(hit).into_iter().chain([hit.1]), |id| id.hash_code()));
            match found.iter_mut().find(|(page, _)| *page == hit.0) {
                Some((_, roots)) => roots.push(hit.1),
                None => found.push((hit.0, vec![hit.1])),
            }
        }
        dangling = walk(deleted.into_iter(), |id| id.hash_code());
        scheduled.extend(&dangling);
    }
    let hashed = found.len() > SMALL;
    ordered(found.iter().cloned(), hashed, |(page, _)| Some(pages[*page].0.hash_code())).unwrap_or(found)
}

/// `build-shape-ref-index`
fn copies(pages: &[(Uuid, &Objects)]) -> FxHashMap<Uuid, Vec<(usize, Uuid)>> {
    let mut copies: FxHashMap<Uuid, Vec<(usize, Uuid)>> = FxHashMap::default();
    for (at, (_, objects)) in pages.iter().enumerate() {
        for layer in objects.ids().filter_map(|id| objects.get(id)) {
            if let Some(main) = layer.shape_ref() {
                copies.entry(main).or_default().push((at, layer.id()));
            }
        }
    }
    copies
}

/// A set as ClojureScript walks it.
pub fn walk<T: Copy + Eq + std::hash::Hash>(items: impl Iterator<Item = T>, hash: impl Fn(&T) -> i32) -> Vec<T> {
    let mut seen = FxHashSet::default();
    let items: Vec<T> = items.filter(|item| seen.insert(*item)).collect();
    let hashed = items.len() > SMALL;
    ordered(items.iter().copied(), hashed, |item| Some(hash(item))).unwrap_or(items)
}

#[cfg(test)]
mod tests {
    use penpot_sync_engine::cljs::kw;
    use penpot_sync_engine::value::Shape;

    use super::*;

    fn layer(objects: &mut Objects, id: u64, parent: u64, main: Option<u64>, children: &[u64]) {
        let mut shape = Shape::default();
        shape.set(kw::ID, Uuid::numbered(id));
        shape.set(kw::TYPE, kw::FRAME);
        shape.set(kw::PARENT_ID, Uuid::numbered(parent));
        shape.set(kw::SHAPES, Value::vector(children.iter().map(|id| Uuid::numbered(*id).into()).collect()));
        if let Some(main) = main {
            shape.set(kw::SHAPE_REF, Uuid::numbered(main));
        }
        objects.set(Uuid::numbered(id), shape);
    }

    #[test]
    fn the_copies_of_the_copies_go_too() {
        let (mut mains, mut others) = (Objects::default(), Objects::default());
        layer(&mut mains, 1, 0, None, &[2]);
        mains.update(Uuid::numbered(1), |main| main.set(kw::MAIN_INSTANCE, true));
        layer(&mut mains, 2, 1, None, &[]);
        layer(&mut mains, 11, 0, Some(1), &[12]);
        layer(&mut mains, 12, 11, Some(2), &[]);
        layer(&mut others, 21, 0, Some(11), &[22]);
        layer(&mut others, 22, 21, Some(12), &[]);
        let pages = [(Uuid::numbered(100), &mains), (Uuid::numbered(101), &others)];
        let found = dangling_copies(&pages, 0, &[Uuid::numbered(2)]);
        assert_eq!(found, [(0, vec![Uuid::numbered(12)]), (1, vec![Uuid::numbered(22)])]);
    }
}
