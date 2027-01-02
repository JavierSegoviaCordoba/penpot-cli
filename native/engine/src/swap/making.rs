// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The new copy in the place of the old one: `generate-new-shape-for-swap` of `app.common.logic.libraries`, and the part of
//! `generate-instantiate-component` that it needs.

use std::sync::Arc;

use crate::apply::order_grid;
use crate::cljs::{Keyword, Uuid, kw};
use crate::component::{has_layout, in_copy, is_head, is_main, sync_group, touch, touched_group};
use crate::grid::{Area, Cells, assign, in_cell_order, push_into};
use crate::model::tree::with_parents;
use crate::model::{Action, Container, File, Files, Objects, Operation};
use crate::refused::{Refused, Result};
use crate::sync::find::find_swap_slot;
use crate::sync::{OF_ITS_PLACE, new_copy_at};
use crate::value::{Point, Shape};

use super::related::swap_slot_group;
use super::steps::Steps;

pub struct Making<'a> {
    pub files: &'a Files,
    pub page: &'a Container,
    pub copy: &'a Arc<Shape>,
    pub library: &'a File,
    pub component: Uuid,
    /// The place of the old one in its parent.
    pub index: Option<usize>,
}

/// `in-any-component?`
fn in_component(objects: &Objects, layer: &Shape) -> bool {
    in_copy(layer) || is_head(layer) || with_parents(objects, layer.id()).any(|layer| is_main(layer))
}

impl Making<'_> {
    /// The head of the new copy, as the old one leaves it.
    pub fn add_to(&self, steps: &mut Steps) -> Result<Shape> {
        let objects = &self.page.objects;
        let missing = || Refused::new("the copy of a swap has no parent or no place");
        let parent = self.copy.parent_id().and_then(|id| objects.get(id)).ok_or_else(missing)?;
        let number = |key| self.copy.get(key).as_number().ok_or_else(missing);
        let at = Point::new(number(kw::X)?, number(kw::Y)?);
        let inside = in_component(objects, parent);

        let mut layers = new_copy_at(self.library, self.component, self.copy.id(), at)?.into_iter();
        let head = layers.next().ok_or_else(missing)?;
        let mut first = head.as_ref().clone();
        first.set(kw::PARENT_ID, parent.id());
        let board = if parent.kind() == Some(kw::FRAME) {
            Some(parent.id())
        } else {
            parent.frame_id()
        };
        first.set(kw::FRAME_ID, board.unwrap_or(Uuid::ZERO));
        if inside {
            first.remove(kw::COMPONENT_ROOT);
        }
        steps.does(add(first.into()))?;
        if has_layout(parent, kw::GRID) {
            self.put_in_its_cell(steps, parent)?;
        }
        layers.for_each(|layer| steps.push(add(layer)));
        steps.apply()?;
        self.keep_its_place(steps, parent.id(), head.as_ref().clone(), inside)
    }

    /// What is of the place and not of the component.
    fn keep_its_place(&self, steps: &mut Steps, parent: Uuid, mut head: Shape, inside: bool) -> Result<Shape> {
        let id = head.id();
        if inside && let Some(slot) = find_swap_slot(self.files, &self.page.objects, self.copy) {
            touch(&mut head, swap_slot_group(slot));
        }
        let kept: Vec<Keyword> = OF_ITS_PLACE
            .iter()
            .map(|name| Keyword::new(name))
            .filter(|key| self.copy.find(*key).is_some())
            .collect();
        let kind = head.kind();
        for group in kept.iter().filter_map(|key| sync_group(kind, *key)) {
            if touched_group(self.copy, group) {
                touch(&mut head, group);
            }
        }
        steps.update(&[id], true, |layer| {
            kept.iter().for_each(|key| layer.set(*key, self.copy.get(*key)));
            Ok(())
        })?;
        steps.does(Action::Move {
            parent_id: parent,
            shapes: vec![id],
            index: self.index,
            ignore_touched: true,
            allow_altering_copies: true,
        })?;
        steps.does(Action::Modify {
            id,
            operations: vec![Operation::SetTouched(head.get(kw::TOUCHED))],
        })?;
        Ok(head)
    }

    /// The cell that the old one had.
    fn put_in_its_cell(&self, steps: &mut Steps, parent: &Shape) -> Result<()> {
        let id = self.copy.id();
        let cells = Cells::of(parent)?;
        let cell = cells.of_layer(id)?.map(|(_, cell)| Area::of(cell)).transpose()?;
        let objects = steps.objects.clone();
        steps.update(&[parent.id()], false, |grid| {
            assign(grid, &objects)?;
            if let Some(cell) = &cell {
                push_into(grid, &[id], cell.row, cell.column)?;
                assign(grid, &objects)?;
            }
            Ok(())
        })?;
        let mut ordered = steps.objects.clone();
        if order_grid(&mut ordered, parent.id())?
            && let Some(grid) = steps.objects.get(parent.id())
        {
            let shapes = in_cell_order(grid)?;
            steps.does(Action::Reorder {
                parent_id: parent.id(),
                shapes,
                allow_altering_copies: false,
            })?;
        }
        Ok(())
    }
}

fn add(shape: Arc<Shape>) -> Action {
    Action::Add {
        id: shape.id(),
        parent_id: shape.parent_id(),
        frame_id: shape.frame_id(),
        index: None,
        ignore_touched: true,
        shape,
    }
}
