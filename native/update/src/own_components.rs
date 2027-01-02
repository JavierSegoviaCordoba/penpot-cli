// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The components of the file itself. When something changes in the main of one of them, its copies in the same file follow, as
//! `watch-component-changes` of frontend/src/app/main/data/workspace/libraries.cljs does, until nothing else changes.

use std::sync::Arc;

use anyhow::Result;
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::component::{component_of, is_main, synced};
use penpot_sync_engine::model::tree::with_parents;
use penpot_sync_engine::model::{File, Objects};
use penpot_sync_engine::sync::{Assets, Task, sync};
use penpot_sync_engine::value::{Map, Shape, Value, ordered};
use rustc_hash::FxHashSet;

use crate::open::Open;
use crate::stopped::Stopped;
use crate::sync::Synced;

/// A set with no more than these is walked as it was made.
const SMALL_SET: usize = 8;
/// Two components that change each other for ever.
const MOST_ROUNDS: usize = 100;

/// What is known of the components of a file that has some.
pub struct Own {
    /// The layers of each page when its components were last looked at.
    seen: Vec<Objects>,
    /// The components that changed.
    pub touched: Vec<Uuid>,
}

impl Own {
    pub fn of<'a>(pages: impl Iterator<Item = &'a Objects> + Clone) -> Option<Self> {
        let has_mains = |page: &Objects| page.ids().filter_map(|id| page.get(id)).any(|layer| is_main(layer));
        pages.clone().any(has_mains).then(|| Self {
            seen: pages.cloned().collect(),
            touched: Vec::new(),
        })
    }
}

/// `component-attr?`
fn follows(attribute: Keyword) -> bool {
    synced(attribute) || [kw::SHAPE_REF, kw::APPLIED_TOKENS, kw::COMPONENT_ID, kw::COMPONENT_FILE].contains(&attribute)
}

fn changes_a_copy(before: &Shape, after: &Shape) -> bool {
    let other = |one: &Shape, two: &Shape| one.attributes().iter().any(|(key, value)| follows(*key) && two.get(*key) != *value);
    other(before, after) || other(after, before)
}

/// `components-changed` of `app.common.files.changes`: the components whose main has in it something that changed.
fn changed(before: &Objects, after: &Objects, found: &mut Vec<Uuid>) {
    let gone = before.ids().filter(|id| !after.contains(*id));
    for id in after.ids().chain(gone) {
        let around = match (before.get(id), after.get(id)) {
            (Some(was), Some(is)) if Arc::ptr_eq(was, is) || !changes_a_copy(was, is) => continue,
            (Some(_), _) => Some(id),
            (None, is) => is.and_then(|is| is.parent_id()).filter(|parent| before.contains(*parent)),
        };
        let layers = around.into_iter().flat_map(|id| with_parents(before, id));
        for component in layers.filter(|layer| is_main(layer)).filter_map(|layer| component_of(layer)) {
            if !found.contains(&component) {
                found.push(component);
            }
        }
    }
}

impl Open<'_> {
    /// What changed until now in the page did not come from an edit, and the copies do not follow it.
    pub fn overlook(&mut self, page: usize, before: &Objects) {
        let Some(own) = &mut self.own else { return };
        let now = &self.pages[page].objects;
        for id in now.ids() {
            if let (Some(was), Some(is)) = (before.get(id), now.get(id))
                && !Arc::ptr_eq(was, is)
            {
                own.seen[page].set(id, is.clone());
            }
        }
    }

    fn changed_components(&mut self) -> Vec<Uuid> {
        let Some(own) = &mut self.own else { return Vec::new() };
        let mut found = Vec::new();
        for (seen, page) in own.seen.iter_mut().zip(&self.pages) {
            changed(seen, &page.objects, &mut found);
            seen.clone_from(&page.objects);
        }
        for id in &found {
            if !own.touched.contains(id) {
                own.touched.push(*id);
            }
        }
        let hashed = found.len() > SMALL_SET;
        ordered(found.iter().copied(), hashed, |id| Some(id.hash_code())).unwrap_or(found)
    }

    /// `waiting`: what has to be laid out of a change that was just made. The components go before it.
    pub fn follow_own(&mut self, mut waiting: Synced) -> Result<()> {
        for _ in 0..MOST_ROUNDS {
            let components = self.changed_components();
            if components.is_empty() {
                if waiting.is_empty() {
                    return Ok(());
                }
                self.lay_out_synced(std::mem::take(&mut waiting))?;
                self.write_positions()?;
            }
            for component in components {
                self.take_opened();
                let task = Task {
                    file: self.id,
                    library: self.id,
                    assets: Some(Assets::Components),
                    asset: Some(component),
                };
                let changes = sync(&self.files, &task)?.redo;
                if !changes.is_empty() {
                    waiting.extend(self.take(&changes)?);
                }
            }
        }
        Err(Stopped::unsupported(
            "the components of the file change each other again and again, and the program does not know when to stop",
        ))
    }
}

/// `:mod-component` with its new date. What it does not say would go away.
pub fn change(file: &File, component: Uuid, now: i64) -> Option<Value> {
    const KEPT: [&str; 8] = [
        "name",
        "path",
        "main-instance-id",
        "main-instance-page",
        "annotation",
        "objects",
        "variant-id",
        "variant-properties",
    ];
    let components = file.data(kw::COMPONENTS);
    let written = components.as_map()?.get(component);
    let mut change = Map::default();
    change.set(kw::TYPE, Keyword::new("mod-component"));
    change.set(kw::ID, component);
    for name in KEPT {
        let value = written.get(Keyword::new(name));
        if !value.is_nil() {
            change.set(Keyword::new(name), value);
        }
    }
    change.set(kw::MODIFIED_AT, Value::Date(now));
    written.as_map()?;
    Some(Value::Map(change.into()))
}

/// The components that changed, as a set is written.
pub fn touched(own: Option<&Own>) -> FxHashSet<Uuid> {
    own.into_iter().flat_map(|own| own.touched.iter().copied()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_inside_of_a_main_counts_and_one_outside_or_of_a_plugin_does_not() {
        let [main, inside, outside, component, new] = [1, 2, 3, 4, 5].map(Uuid::numbered);
        let layer = |id: Uuid, parent: Uuid| -> Shape {
            let attributes = [
                (kw::ID, Value::from(id)),
                (kw::PARENT_ID, parent.into()),
                (kw::TYPE, Keyword::new("rect").into()),
            ];
            attributes.into_iter().collect()
        };
        let mut before = Objects::default();
        for (id, parent) in [(Uuid::ZERO, Uuid::ZERO), (main, Uuid::ZERO), (inside, main), (outside, Uuid::ZERO)] {
            before.set(id, layer(id, parent));
        }
        before.update(main, |layer| {
            layer.set(kw::MAIN_INSTANCE, true);
            layer.set(kw::COMPONENT_ID, component);
        });
        let found = |after: &Objects| {
            let mut found = Vec::new();
            changed(&before, after, &mut found);
            found
        };
        let with = |id: Uuid, key, value: Value| {
            let mut after = before.clone();
            after.update(id, |layer| layer.set(key, value));
            found(&after)
        };
        assert_eq!(with(inside, kw::FILLS, 1.0.into()), [component]);
        assert!(with(outside, kw::FILLS, 1.0.into()).is_empty());
        assert!(with(inside, Keyword::new("plugin-data"), 1.0.into()).is_empty());
        let mut after = before.clone();
        after.remove(inside);
        assert_eq!(found(&after), [component]);
        let mut after = before.clone();
        after.set(new, layer(new, main));
        assert_eq!(found(&after), [component]);
    }
}
