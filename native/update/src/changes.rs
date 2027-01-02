// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The changes that take a file as it was to the updated one: how each layer ends, said once. As `forward` of `history.cljs`, in an order that Penpot
//! can apply: what is new, from the outside in; then each layer, with its children in their order; and last what is deleted.

use std::sync::Arc;

use anyhow::{Context, Result, ensure};
use penpot_sync_engine::apply::apply;
use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::model::{Action, Change, ContainerId, Files, Objects, Operation};
use penpot_sync_engine::value::{Shape, Value};

use crate::open::Open;
use crate::{own_components, page_data};

impl Open<'_> {
    /// From the file that was read to this one, as Penpot says them.
    pub fn changes(&self, before: &Files) -> Result<Value> {
        let before = before.get(&self.id).context("the file of before is not there")?;
        let data = self.file().value.get(kw::DATA);
        let mut all = Vec::new();
        for page in self.pages.iter().filter(|page| page.changed) {
            let old = before.page(page.id).context("a page is new")?;
            let container = ContainerId::Page(page.id);
            let actions = actions(&old.objects, &page.objects)?;
            all.extend(page_data::changes(&page_data::page_of(&data, page.id), page));
            all.extend(actions.into_iter().map(|action| Change { container, action }.to_value()));
        }
        let touched = self.own.iter().flat_map(|own| &own.touched);
        all.extend(touched.filter_map(|id| own_components::change(self.file(), *id, self.time)));
        Ok(Value::vector(all))
    }
}

/// What takes the layers of a page from `before` to `after`. It is done here too, so what is given is known to end there.
fn actions(before: &Objects, after: &Objects) -> Result<Vec<Action>> {
    let mut sink = Sink {
        page: before.clone(),
        done: Vec::new(),
    };
    for layer in layers(after).filter(|layer| !before.contains(layer.id())) {
        let inside_of_new = layer.parent_id().is_some_and(|parent| !before.contains(parent));
        if !inside_of_new {
            add(&mut sink, before, after, layer)?;
        }
    }
    for layer in layers(after) {
        if before.get(layer.id()).is_none_or(|old| !Arc::ptr_eq(old, layer)) || added_inside(before, after, layer) {
            sink.end_as(layer)?;
        }
    }
    let gone = |id: &Uuid| !after.contains(*id);
    let deleted: Vec<&Arc<Shape>> = layers(before).filter(|layer| gone(&layer.id())).collect();
    for layer in &deleted {
        // What it had inside and is now in another place does not go with it.
        if layer.children().iter().any(|child| !gone(child)) {
            let mut left = layer.as_ref().clone();
            let children = layer.children().iter().copied().filter(gone).map(Value::Uuid);
            left.set(kw::SHAPES, Value::vector(children.collect()));
            sink.end_as(&left)?;
        }
    }
    for layer in deleted {
        if layer.parent_id().is_none_or(|parent| !gone(&parent)) {
            let (id, ignore_touched) = (layer.id(), true);
            sink.take(Action::Delete { id, ignore_touched })?;
        }
    }
    let same = |layer: &Arc<Shape>| sink.page.get(layer.id()).is_some_and(|now| ends(now, layer).is_empty());
    ensure!(
        layers(after).all(same) && sink.page.ids().count() == after.ids().count(),
        "the changes of a page do not take it to how it ends"
    );
    Ok(sink.done)
}

/// A page, and what was done to it.
struct Sink {
    page: Objects,
    done: Vec<Action>,
}

impl Sink {
    fn take(&mut self, action: Action) -> Result<()> {
        apply(&mut self.page, &action)?;
        self.done.push(action);
        Ok(())
    }

    fn end_as(&mut self, layer: &Shape) -> Result<()> {
        let id = layer.id();
        let now = self.page.get(id).context("a layer that changes is not there")?;
        let operations = ends(now, layer);
        if operations.is_empty() {
            return Ok(());
        }
        self.take(Action::Modify { id, operations })
    }
}

/// A new layer, and the new ones inside of it.
fn add(sink: &mut Sink, before: &Objects, after: &Objects, layer: &Arc<Shape>) -> Result<()> {
    let mut pending = vec![layer];
    while let Some(layer) = pending.pop() {
        let mut alone = layer.as_ref().clone();
        if layer.has(kw::SHAPES) {
            alone.set(kw::SHAPES, Value::vector(Vec::new()));
        }
        sink.take(Action::Add {
            id: layer.id(),
            parent_id: layer.parent_id(),
            frame_id: layer.frame_id(),
            index: None,
            ignore_touched: true,
            shape: alone.into(),
        })?;
        let inside = layer.children().iter().rev().filter(|child| !before.contains(**child));
        pending.extend(inside.filter_map(|child| after.get(*child)));
    }
    Ok(())
}

/// Adding a layer puts it at the end of its parent, which then has to get its order back.
fn added_inside(before: &Objects, after: &Objects, layer: &Shape) -> bool {
    layer.children().iter().any(|child| !before.contains(*child) && after.contains(*child))
}

fn layers(objects: &Objects) -> impl Iterator<Item = &Arc<Shape>> {
    objects.ids().filter_map(|id| objects.get(id))
}

/// What has to be set in a layer. One that is not there is a nil.
fn ends(from: &Shape, to: &Shape) -> Vec<Operation> {
    if from == to {
        return Vec::new();
    }
    let (old, new) = (from.attributes(), to.attributes());
    let lost = old.iter().map(|(key, _)| *key).filter(|key| to.find(*key).is_none());
    let keys = new.iter().map(|(key, _)| *key).chain(lost);
    let changed = keys.filter_map(|key| {
        let value = to.get(key);
        (from.get(key) != value).then_some((key, value))
    });
    changed
        .map(|(attribute, value)| Operation::Set {
            attribute,
            value,
            ignore_touched: Some(true),
            ignore_geometry: Some(true),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    fn id(own: u64) -> Uuid {
        if own == 0 { Uuid::ZERO } else { Uuid::numbered(own) }
    }

    /// Each layer with its parent, its name and what it has inside.
    fn page(layers: &[(u64, u64, &str, &[u64])]) -> Objects {
        let mut page = Objects::default();
        for (own, parent, name, children) in layers {
            let layer: Shape = [
                (kw::ID, Value::from(id(*own))),
                (kw::PARENT_ID, id(*parent).into()),
                (kw::FRAME_ID, Uuid::ZERO.into()),
                (kw::TYPE, kw::FRAME.into()),
                (kw::NAME, (*name).into()),
                (kw::SHAPES, Value::vector(children.iter().map(|child| id(*child).into()).collect())),
            ]
            .into_iter()
            .collect();
            page.set(id(*own), layer);
        }
        page
    }

    fn kinds(actions: &[Action]) -> BTreeMap<&'static str, usize> {
        let mut kinds = BTreeMap::new();
        for action in actions {
            let kind = match action {
                Action::Add { .. } => "add",
                Action::Modify { .. } => "modify",
                Action::Delete { .. } => "delete",
                _ => "other",
            };
            *kinds.entry(kind).or_default() += 1;
        }
        kinds
    }

    #[test]
    fn a_page_that_is_the_same_needs_nothing() {
        let page = page(&[(0, 0, "root", &[1]), (1, 0, "card", &[])]);
        assert!(actions(&page, &page).unwrap().is_empty());
    }

    #[test]
    fn what_is_new_goes_in_from_the_outside_and_the_order_is_right_at_the_end() {
        let before = page(&[(0, 0, "root", &[1]), (1, 0, "card", &[])]);
        let after = page(&[
            (0, 0, "root", &[2, 1]),
            (1, 0, "card", &[]),
            (2, 0, "row", &[4, 3]),
            (3, 2, "a", &[]),
            (4, 2, "b", &[]),
        ]);
        let found = actions(&before, &after).unwrap();
        assert!(matches!(&found[0], Action::Add { id: first, .. } if *first == id(2)));
        // Only the root: in the new row, each one went already to its place.
        assert_eq!(kinds(&found), BTreeMap::from([("add", 3), ("modify", 1)]));
    }

    #[test]
    fn what_leaves_a_layer_that_is_deleted_stays() {
        let before = page(&[(0, 0, "root", &[1]), (1, 0, "card", &[2, 3]), (2, 1, "kept", &[]), (3, 1, "lost", &[])]);
        let after = page(&[(0, 0, "root", &[2]), (2, 0, "kept", &[])]);
        let found = actions(&before, &after).unwrap();
        assert_eq!(kinds(&found), BTreeMap::from([("delete", 1), ("modify", 3)]));
    }

    #[test]
    fn what_a_layer_no_longer_has_is_a_nil() {
        let (mut old, mut new) = (Shape::default(), Shape::default());
        old.set(kw::NAME, "John");
        new.set(kw::HIDDEN, true);
        let set = |key, value: Value| Operation::Set {
            attribute: key,
            value,
            ignore_touched: Some(true),
            ignore_geometry: Some(true),
        };
        assert_eq!(ends(&old, &new), [set(kw::HIDDEN, true.into()), set(kw::NAME, Value::Nil)]);
    }
}
