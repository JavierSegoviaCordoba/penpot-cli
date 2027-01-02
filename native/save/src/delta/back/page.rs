// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The layers of a page after going back: the ones that went away come again, from the outside in; then each one is as it was; and last the new ones go.

use std::sync::Arc;

use anyhow::Result;
use penpot_sync_engine::apply::apply;
use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::model::{Change, Objects};
use penpot_sync_engine::value::Value;
use rustc_hash::{FxHashMap, FxHashSet};

use super::conflict::names;
use super::layer::{self, sets, union};
use super::{Back, Conflict, How, change, page_own};
use crate::delta::quiet::with;
use crate::delta::{PageDelta, Pair};
use crate::same::{FAR, as_saved};
use crate::state::Page;

struct Layers<'a> {
    now: &'a Objects,
    page: &'a PageDelta,
    exact: bool,
    /// The ones that went away and have to come again.
    lost: FxHashMap<Uuid, &'a Value>,
}

fn of(layers: &Objects, id: Uuid) -> Option<Value> {
    layers.get(id).map(|layer| Value::Shape(layer.clone()))
}

fn parent(layer: &Value) -> Option<Uuid> {
    layer.get(kw::PARENT_ID).as_uuid()
}

pub fn back(now: &Page, page: &PageDelta, how: How, back: &mut Back) -> Result<()> {
    let is_lost = |(id, pair): &&(Uuid, Pair)| !pair.before.is_nil() && pair.after.is_nil() && !now.layers.contains(*id);
    let layers = Layers {
        now: &now.layers,
        page,
        exact: matches!(how, How::Exact),
        lost: page.layers.iter().filter(is_lost).map(|(id, pair)| (*id, &pair.before)).collect(),
    };
    layers.back(back)?;
    if let Some(own) = &page.own {
        page_own::back(now, own, &mut back.changes);
    }
    Ok(())
}

impl Layers<'_> {
    fn back(&self, back: &mut Back) -> Result<()> {
        // How each layer has to end, in the order in which it is said.
        let mut wanted: Vec<(Uuid, Value)> = Vec::new();
        for (id, pair) in self.page.layers.iter().filter(|(_, pair)| !pair.before.is_nil() && !pair.after.is_nil()) {
            match of(self.now, *id) {
                None => back.conflicts.push(self.say(*id, &pair.before, "somebody deleted it after")),
                Some(_) if self.exact => wanted.push((*id, pair.before.clone())),
                Some(there) => {
                    let (target, odd) = layer::back(pair, &there);
                    if !odd.is_empty() {
                        let what = format!("somebody changed it after: {}", names(&odd));
                        back.conflicts.push(self.say(*id, &there, &what));
                    }
                    wanted.push((*id, target));
                }
            }
        }
        let goes = self.new_ones(&mut back.conflicts);
        let lost = self.lost_in_order(&mut back.conflicts);
        wanted.extend(lost.iter().map(|(id, layer)| (*id, (*layer).clone())));
        for id in &goes {
            let there = of(self.now, *id).unwrap_or_default();
            let inside = there.get(kw::SHAPES);
            let is_ours = |id: &&Value| id.as_uuid().is_some_and(|id| goes.contains(&id));
            let inside = inside.items().filter(|inside| !inside.is_empty());
            let inside = inside.map(|inside| inside.iter().filter(is_ours).cloned().collect());
            let target = match inside {
                Some(inside) => with(&there, kw::SHAPES, Value::vector(inside)),
                None => there,
            };
            wanted.push((*id, target));
        }

        let mut then = self.now.clone();
        for (id, layer) in lost {
            let add = self.add(id, layer);
            apply(&mut then, &Change::from_value(&add)?.action)?;
            if !then.is_hashed() {
                then.settle();
            }
            back.changes.push(add);
        }
        let mods = wanted.iter().filter_map(|(id, target)| sets(self.page.id, *id, &of(&then, *id)?, target));
        back.changes.extend(mods);
        for id in goes.iter().filter(|id| !self.is_inside_of(&goes, **id)) {
            let said = [
                (kw::ID, (*id).into()),
                (kw::PAGE_ID, self.page.id.into()),
                (kw::IGNORE_TOUCHED, true.into()),
            ];
            back.changes.push(change("del-obj", said));
        }
        Ok(())
    }

    fn say(&self, id: Uuid, layer: &Value, what: &str) -> Conflict {
        Conflict::of(id, layer, what).in_page(&self.page.name)
    }

    /// The ones that the write made and are still there.
    fn new_ones(&self, conflicts: &mut Vec<Conflict>) -> FxHashSet<Uuid> {
        let mut goes = FxHashSet::default();
        for (id, pair) in self.page.layers.iter().filter(|(_, pair)| pair.before.is_nil()) {
            let Some(there) = of(self.now, *id) else { continue };
            goes.insert(*id);
            if self.exact {
                continue;
            }
            let is_odd = |key: &_| *key != kw::POSITION_DATA && !as_saved(&pair.after.get(*key), &there.get(*key), FAR);
            let odd: Vec<_> = union(&pair.after, &there).into_iter().filter(is_odd).collect();
            if !odd.is_empty() {
                let what = format!("it is new and somebody changed it after: {}", names(&odd));
                conflicts.push(self.say(*id, &there, &what));
            }
        }
        goes
    }

    fn is_inside_of(&self, goes: &FxHashSet<Uuid>, id: Uuid) -> bool {
        let parent = self.now.get(id).and_then(|layer| layer.parent_id());
        parent.is_some_and(|parent| parent != id && goes.contains(&parent))
    }

    /// A layer needs its parent, so the ones of the outside go first.
    fn lost_in_order(&self, conflicts: &mut Vec<Conflict>) -> Vec<(Uuid, &Value)> {
        let mut lost: Vec<(usize, Uuid, &Value)> = Vec::new();
        for (id, _) in &self.page.layers {
            let Some(layer) = self.lost.get(id) else { continue };
            let has_place = parent(layer).is_some_and(|parent| self.now.contains(parent) || self.lost.contains_key(&parent));
            if !has_place {
                conflicts.push(self.say(*id, layer, "the layer where it was is not there"));
            }
            lost.push((self.depth(layer), *id, layer));
        }
        lost.sort_by_key(|(depth, ..)| *depth);
        lost.into_iter().map(|(_, id, layer)| (id, layer)).collect()
    }

    fn depth(&self, layer: &Value) -> usize {
        let above = |layer: &&Value| parent(layer).and_then(|parent| self.lost.get(&parent)).copied();
        // What is inside of itself does not end.
        std::iter::successors(above(&layer), above).take(self.lost.len()).count()
    }

    fn add(&self, id: Uuid, layer: &Value) -> Value {
        let alone = if layer.get(kw::SHAPES).is_nil() {
            layer.clone()
        } else {
            with(layer, kw::SHAPES, Value::Vector(Arc::default()))
        };
        let said = [
            (kw::ID, id.into()),
            (kw::PAGE_ID, self.page.id.into()),
            (kw::FRAME_ID, layer.get(kw::FRAME_ID)),
            (kw::PARENT_ID, layer.get(kw::PARENT_ID)),
            (kw::IGNORE_TOUCHED, true.into()),
            (kw::OBJ, alone),
        ];
        change("add-obj", said)
    }
}
