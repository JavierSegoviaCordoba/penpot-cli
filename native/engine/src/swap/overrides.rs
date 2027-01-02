// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The values that a person had given to a layer go to the one that has its place: `update-attrs-on-switch` of `app.common.logic.libraries`.

use crate::cljs::{Keyword, kw};
use crate::component::{sync_group, touch, updatable};
use crate::geom::move_shape;
use crate::model::tree::parent_ids;
use crate::model::{Action, Container, Operation};
use crate::refused::Result;
use crate::sync::Changes;
use crate::sync::follow::{ParentChange, modifiers};
use crate::sync::place::{corner, reposition};
use crate::sync::tokens::{put_tokens, tokens_of};
use crate::value::{Shape, Value};

use super::allowed::is_allowed;
use super::geometry::{fixed, path_value, same_size, sized};
use super::refs::has_touched;
use super::steps::Steps;
use super::text::content;

#[derive(Clone, Copy)]
pub struct Roots<'a> {
    pub old: &'a Shape,
    pub new: &'a Shape,
}

const TEXT_GROUPS: [Keyword; 3] = [kw::TEXT_CONTENT_TEXT, kw::TEXT_CONTENT_ATTRIBUTE, kw::TEXT_CONTENT_STRUCTURE];
const OF_THE_BOX: [Keyword; 5] = [kw::POINTS, kw::SELRECT, kw::WIDTH, kw::HEIGHT, kw::POSITION_DATA];

/// The layer after the swap, the one before, and the main that this one had.
struct Layers<'a> {
    now: &'a Shape,
    old: &'a Shape,
    main: &'a Shape,
}

pub fn take_overrides(steps: &mut Steps, page: &Container, now: &Shape, old: &Shape, main: &Shape, roots: Roots<'_>) -> Result<()> {
    let parent_of = |shape: &Shape, objects: &crate::model::Objects| shape.parent_id().and_then(|id| objects.get(id)).cloned();
    let old = match (parent_of(old, &page.objects), parent_of(now, &steps.objects)) {
        (Some(before), Some(after)) => resized(
            old,
            ParentChange {
                before: &before,
                after: &after,
            },
        )?,
        _ => old.clone(),
    };
    let old = reposition(&old, roots.old, roots.new)?;
    let layers = Layers { now, old: &old, main };
    let mut set: Vec<(Keyword, Value)> = Vec::new();
    for attribute in updatable().iter().copied() {
        let Some(value) = layers.value(attribute)? else { continue };
        if now.kind() == Some(kw::TEXT) && old.kind() == Some(kw::TEXT) && attribute == kw::CONTENT {
            set.push((kw::POSITION_DATA, Value::Nil));
        }
        if attribute == kw::ROTATION {
            set.extend([kw::TRANSFORM, kw::TRANSFORM_INVERSE].map(|key| (key, old.get(key))));
        }
        set.push((attribute, value));
    }
    if set.is_empty() {
        return Ok(());
    }
    let changed: Vec<Keyword> = set.iter().map(|(attribute, _)| *attribute).collect();
    let mut operations = vec![Operation::SetTouched(layers.groups(&changed))];
    operations.extend(set.into_iter().map(|(attribute, value)| Operation::untouched(attribute, value)));
    steps.push(Action::Modify { id: now.id(), operations });
    steps.does(Action::Register {
        shapes: parent_ids(&page.objects, now.id()),
    })?;

    let grid = |attribute: &&Keyword| **attribute != kw::LAYOUT_GRID_CELLS;
    let mut tokens: Vec<Keyword> = changed.iter().filter(grid).flat_map(|attribute| tokens_of(*attribute)).copied().collect();
    tokens.sort_unstable();
    tokens.dedup();
    let mut changes = Changes::new(&steps.container());
    put_tokens(&mut changes, now, &old, tokens)?;
    steps.concat(changes);
    steps.apply()
}

/// `resize-with-parent`
fn resized(shape: &Shape, parent: ParentChange<'_>) -> Result<Shape> {
    let modifiers = modifiers(shape, parent)?;
    let mut resized = shape.clone();
    if !modifiers.is_empty() {
        modifiers.apply(&mut resized)?;
        let back = corner(shape)?.minus(corner(&resized)?);
        move_shape(&mut resized, back)?;
    }
    Ok(resized)
}

impl Layers<'_> {
    fn is_touched(&self, group: Option<Keyword>) -> bool {
        has_touched(&self.old.get(kw::TOUCHED), group)
    }

    /// What the new layer says that somebody changed.
    fn groups(&self, changed: &[Keyword]) -> Value {
        let mut groups = Shape::default();
        groups.set(kw::TOUCHED, self.now.get(kw::TOUCHED));
        let updated: Vec<Keyword> = changed.iter().filter_map(|attribute| sync_group(self.old.kind(), *attribute)).collect();
        updated.iter().for_each(|group| touch(&mut groups, *group));
        if updated.contains(&kw::CONTENT_GROUP) {
            let of_text = TEXT_GROUPS.into_iter().filter(|group| self.is_touched(Some(*group)));
            of_text.for_each(|group| touch(&mut groups, group));
        }
        groups.get(kw::TOUCHED)
    }

    fn is_skipped(&self, attribute: Keyword) -> Result<bool> {
        let Self { now, old, main } = self;
        let grows = [kw::AUTO_HEIGHT, kw::AUTO_WIDTH].map(Some).contains(&now.get(kw::GROW_TYPE).as_keyword());
        let other_in_mains = || ![kw::POINTS, kw::SELRECT, kw::CONTENT].contains(&attribute) && main.get(attribute) != now.get(attribute);
        Ok((now.kind() == Some(kw::TEXT) && grows && OF_THE_BOX.contains(&attribute))
            || !is_allowed(attribute, now.kind())
            || old.get(attribute) == now.get(attribute)
            || same_size(old, main, attribute)?
            || !self.is_touched(sync_group(old.kind(), attribute))
            || other_in_mains()
            || (attribute == kw::CONTENT && old.kind() != now.kind()))
    }

    /// The value that it has to have, when it is another one. A nil takes it away.
    fn value(&self, attribute: Keyword) -> Result<Option<Value>> {
        if self.is_skipped(attribute)? {
            return Ok(None);
        }
        let Self { now, old, main } = self;
        let is_text = |shape: &Shape| shape.kind() == Some(kw::TEXT);
        let shapes = [kw::SELRECT, kw::POINTS].contains(&attribute);
        let of_path = now.kind() == Some(kw::PATH) && (shapes || attribute == kw::CONTENT);
        let is_fixed = [kw::LAYOUT_ITEM_H_SIZING, kw::LAYOUT_ITEM_V_SIZING].map(|side| old.get(side).as_keyword() == Some(kw::FIX));
        let is_fixed = is_fixed.contains(&true);
        let forgets_lines = is_text(old)
            && [kw::POSITION_DATA, kw::SELRECT].contains(&attribute)
            && old.get(kw::POSITION_DATA) != now.get(kw::POSITION_DATA)
            && self.is_touched(Some(kw::GEOMETRY_GROUP));
        let other_size = || [kw::WIDTH, kw::HEIGHT].into_iter().any(|side| main.get(side) != now.get(side));
        if (forgets_lines && attribute == kw::SELRECT) || (shapes && !of_path && !is_fixed && other_size()) {
            return Ok(None);
        }
        let value = match () {
            () if forgets_lines => Value::Nil,
            () if is_text(now) && is_text(old) && attribute == kw::CONTENT => content(
                &old.get(kw::CONTENT),
                &now.get(kw::CONTENT),
                &main.get(kw::CONTENT),
                &old.get(kw::TOUCHED),
            )?,
            () if of_path => path_value(old, now, main, attribute)?,
            () if is_fixed && (shapes || [kw::WIDTH, kw::HEIGHT].contains(&attribute)) => fixed(old, now, main, attribute)?,
            () if shapes => sized(now, old, attribute)?,
            () => old.get(attribute),
        };
        Ok((value != now.get(attribute)).then_some(value))
    }
}
