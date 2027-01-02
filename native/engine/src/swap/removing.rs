// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The old copy goes away: `generate-delete-shapes` with `:allow-altering-copies`, for one layer.

use crate::apply::resize_parents;
use crate::cljs::{Keyword, Uuid, kw};
use crate::model::tree::parent_ids;
use crate::model::{Action, Objects, Operation};
use crate::refused::Result;
use crate::value::{Shape, Value};

use super::steps::Steps;

pub struct Removing<'a> {
    pub id: Uuid,
    /// `ignore-children-fn`: nobody asks to delete these ones, nor what they have inside.
    pub stays: &'a dyn Fn(Uuid) -> bool,
    /// `ignore-mask`: a group keeps its mask without the layer that was the mask.
    pub keeps_mask: bool,
}

/// `get-children-ids` with `ignore-children-fn`.
fn inside(objects: &Objects, id: Uuid, stays: &dyn Fn(Uuid) -> bool, found: &mut Vec<Uuid>) {
    let children = objects.get(id).map(|layer| layer.children()).unwrap_or_default();
    let children: Vec<Uuid> = children.iter().copied().filter(|id| !stays(*id)).collect();
    found.extend(&children);
    for child in children {
        inside(objects, child, stays, found);
    }
}

fn goes_to(interaction: &Value, id: Uuid) -> bool {
    let kind = interaction.get(Keyword::new("action-type")).as_keyword().map(Keyword::name);
    let has = matches!(kind, Some("navigate" | "open-overlay" | "toggle-overlay" | "close-overlay"));
    has && interaction.get(Keyword::new("destination")).as_uuid() == Some(id)
}

fn without_destination(layer: &Shape, id: Uuid) -> Option<Value> {
    let interactions = layer.get(kw::INTERACTIONS);
    let all = interactions.items()?;
    let left: Vec<Value> = all.iter().filter(|one| !goes_to(one, id)).cloned().collect();
    (left.len() < all.len()).then(|| Value::vector(left))
}

impl Removing<'_> {
    /// Its parents, the nearest one first.
    pub fn add_to(&self, steps: &mut Steps) -> Result<Vec<Uuid>> {
        let objects = steps.objects.clone();
        let parents = parent_ids(&objects, self.id);
        let mut ids = Vec::new();
        inside(&objects, self.id, self.stays, &mut ids);
        for id in ids.into_iter().rev() {
            steps.push(Action::Delete { id, ignore_touched: true });
        }
        steps.push(Action::Delete {
            id: self.id,
            ignore_touched: false,
        });
        steps.apply()?;
        self.measure_groups(steps, &parents)?;
        if !self.keeps_mask
            && let Some(parent) = parents.first().and_then(|id| objects.get(*id))
            && parent.get(kw::MASKED_GROUP).truthy()
            && parent.children().first() == Some(&self.id)
        {
            steps.update(&[parent.id()], false, |group| {
                group.set(kw::MASKED_GROUP, false);
                Ok(())
            })?;
        }
        let pointing = objects
            .ids()
            .filter(|id| objects.get(*id).is_some_and(|layer| without_destination(layer, self.id).is_some()));
        let pointing: Vec<Uuid> = pointing.collect();
        steps.update(&pointing, false, |layer| {
            if let Some(left) = without_destination(layer, self.id) {
                layer.set(kw::INTERACTIONS, left);
            }
            Ok(())
        })?;
        Ok(parents)
    }

    /// `resize-parents`
    fn measure_groups(&self, steps: &mut Steps, parents: &[Uuid]) -> Result<()> {
        let mut measured = steps.objects.clone();
        for id in resize_parents(&mut measured, parents)? {
            let (Some(before), Some(after)) = (steps.objects.get(id), measured.get(id)) else {
                continue;
            };
            let attributes = before.attributes();
            let changed = attributes.iter().map(|(key, _)| *key).filter(|key| before.get(*key) != after.get(*key));
            let operations = changed.map(|key| Operation::untouched(key, after.get(key))).collect();
            steps.push(Action::Modify { id, operations });
        }
        steps.apply()
    }
}
