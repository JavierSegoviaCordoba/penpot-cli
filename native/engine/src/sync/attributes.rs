// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Copies to a layer the attributes that changed in its main: `update-attrs`. What is in a group that somebody touched in the copy stays.

use super::builder::Changes;
use super::same::same;
use super::text::half_text;
use super::tokens::update_tokens;
use crate::cljs::{Keyword, kw};
use crate::component::{component_of, file_of, is_head, is_main_of, is_nested_copy_head, sync_group, touched, updatable};
use crate::geom::Modifiers;
use crate::model::tree::parent_ids;
use crate::model::{Action, Container, Operation};
use crate::refused::Result;
use crate::value::{Shape, Value};

/// The operations of a layer and the ones that take them back.
struct Operations<'a> {
    copy: &'a Shape,
    set: Vec<(Keyword, Value)>,
}

impl Operations<'_> {
    fn has(&self, attribute: Keyword) -> bool {
        self.set.iter().any(|(found, _)| *found == attribute)
    }

    /// `reset-stale-position-data`: where the letters of a text are is measured again when the text moves and they do not.
    fn reset_letters(&mut self) {
        let moved = |(attribute, _): &(Keyword, Value)| sync_group(Some(kw::TEXT), *attribute) == Some(kw::GEOMETRY_GROUP);
        if self.copy.kind() == Some(kw::TEXT)
            && !self.copy.get(kw::POSITION_DATA).is_nil()
            && self.set.iter().any(moved)
            && !self.has(kw::POSITION_DATA)
        {
            self.set.push((kw::POSITION_DATA, Value::Nil));
        }
    }

    /// `add-update-attr-changes`.
    fn add_to(self, changes: &mut Changes, container: &Container) -> Result<()> {
        if self.set.is_empty() {
            return Ok(());
        }
        let id = self.copy.id();
        let parents = parent_ids(&container.objects, id);
        let back = |(attribute, _): &(Keyword, Value)| Operation::untouched(*attribute, self.copy.get(*attribute));
        let undo = self.set.iter().rev().map(back).collect();
        let redo = self
            .set
            .into_iter()
            .map(|(attribute, value)| Operation::untouched(attribute, value))
            .collect();
        changes.redo(Action::Modify { id, operations: redo });
        changes.redo(Action::Register { shapes: parents.clone() });
        changes.undo(Action::Register { shapes: parents });
        changes.undo(Action::Modify { id, operations: undo });
        changes.apply()
    }
}

/// `main` is already in the place of the copy.
pub fn update_attributes(changes: &mut Changes, container: &Container, copy: &Shape, main: &Shape) -> Result<()> {
    let groups = copy.get(kw::TOUCHED);
    let is_touched = |group: Option<Keyword>| group.is_some_and(|group| touched(&groups, group));
    let sized = with_own_text_size(main, copy, &groups)?;
    let main = sized.as_ref().unwrap_or(main);
    let final_kind = if is_touched(Some(kw::GEOMETRY_GROUP)) {
        copy.kind()
    } else {
        main.kind()
    };

    let mut operations = Operations { copy, set: Vec::new() };
    for attribute in updatable().iter().copied() {
        let group = sync_group(main.kind(), attribute).or_else(|| sync_group(copy.kind(), attribute));
        let is_text = main.kind() == Some(kw::TEXT);
        let equal = same(attribute, main, copy)?;
        let is_half_text = is_text && attribute == kw::CONTENT && is_touched(group);
        let mut skip = equal || (is_touched(group) && !is_half_text);
        let mut value = Value::Nil;
        if !skip {
            let forget_letters = is_text && attribute == kw::POSITION_DATA && is_touched(Some(kw::GEOMETRY_GROUP));
            value = match () {
                () if forget_letters => Value::Nil,
                () if is_half_text => half_text(&copy.get(kw::CONTENT), &main.get(kw::CONTENT), &groups)?,
                () => main.get(attribute),
            };
        }
        if attribute == kw::BOOL_TYPE {
            if final_kind != Some(kw::BOOL) {
                (skip, value) = (false, Value::Nil);
            } else if value.is_nil() {
                skip = true;
            }
        }
        if skip || value == copy.get(attribute) {
            continue;
        }
        if is_half_text {
            operations.set.push((kw::POSITION_DATA, Value::Nil));
        }
        operations.set.push((attribute, value));
    }
    operations.reset_letters();
    operations.add_to(changes, container)?;
    take_component(changes, copy, main)?;
    update_tokens(changes, copy, main, &groups)
}

/// `with-own-text-size`: the sides that the text of a copy decides are not the ones of its main.
fn with_own_text_size(main: &Shape, copy: &Shape, groups: &Value) -> Result<Option<Shape>> {
    if copy.kind() != Some(kw::TEXT) || !touched(groups, kw::CONTENT_GROUP) {
        return Ok(None);
    }
    let from = if touched(groups, kw::TEXT_FONT_GROUP) { copy } else { main };
    let grows = from.get(kw::GROW_TYPE).as_keyword();
    let fills = |side| copy.get(side).as_keyword() == Some(kw::FILL);
    let wide = grows == Some(kw::AUTO_WIDTH) && !fills(kw::LAYOUT_ITEM_H_SIZING);
    let high = (grows == Some(kw::AUTO_WIDTH) || grows == Some(kw::AUTO_HEIGHT)) && !fills(kw::LAYOUT_ITEM_V_SIZING);
    let side = |own: bool, side| copy.get(side).as_number().filter(|_| own);
    let (width, height) = (side(wide, kw::WIDTH), side(high, kw::HEIGHT));
    if width.is_none() && height.is_none() {
        return Ok(None);
    }
    let mut sized = main.clone();
    Modifiers::change_size(main, width, height)?.apply(&mut sized)?;
    Ok(Some(sized))
}

/// `check-detached-main` and `check-swapped-main`: a nested copy is of the component that its main is of.
fn take_component(changes: &mut Changes, copy: &Shape, main: &Shape) -> Result<()> {
    if !is_main_of(main, copy) {
        return Ok(());
    }
    if is_nested_copy_head(copy) && !is_head(main) {
        changes.update(&[copy.id()], true, |shape| {
            for attribute in [kw::COMPONENT_ROOT, kw::COMPONENT_FILE, kw::COMPONENT_ID, kw::MAIN_INSTANCE] {
                shape.remove(attribute);
            }
            Ok(())
        })?;
    }
    let other = (component_of(copy), file_of(copy)) != (component_of(main), file_of(main));
    if is_head(copy) && is_head(main) && other {
        changes.update(&[copy.id()], true, |shape| {
            shape.set(kw::COMPONENT_ID, main.get(kw::COMPONENT_ID));
            shape.set(kw::COMPONENT_FILE, main.get(kw::COMPONENT_FILE));
            Ok(())
        })?;
    }
    Ok(())
}
