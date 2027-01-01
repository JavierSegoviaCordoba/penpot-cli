// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Makes one copy of a component as its main is now: `generate-sync-shape-direct`.

use std::sync::Arc;

use super::attributes::update_attributes;
use super::builder::Changes;
use super::children::{Step, compare};
use super::find::{component_of_head, direct_copy, find_main_container, ref_shape};
use super::follow::{self, ParentChange, distance, follow_parent, update_geometry};
use super::layers::{self, Roots};
use super::place::{corner, reposition};
use super::{flex, grid};
use crate::cljs::{Uuid, kw};
use crate::component::{has_layout, in_copy, touched_group};
use crate::model::{Component, Container, File, Files, Objects};
use crate::refused::{Refused, Result};
use crate::value::Shape;

/// What is the same for every layer of the copy.
struct Sync<'a> {
    files: &'a Files,
    container: &'a Container,
    file: &'a File,
    component: &'a Component,
    roots: Roots<'a>,
}

pub fn sync_copy(changes: &mut Changes, files: &Files, container: &Container, id: Uuid) -> Result<()> {
    let objects = &container.objects;
    let Some(copy) = objects.get(id).filter(|shape| in_copy(shape)) else {
        return Ok(());
    };
    let Some((file, component)) = component_of_head(files, copy, true) else {
        return Ok(());
    };
    // The ones inside of another copy take it from there.
    if !direct_copy(files, objects, copy, Some(component.id)) {
        return Ok(());
    }
    let Some(main) = ref_shape(file, component, copy) else { return Ok(()) };
    let sync = Sync {
        files,
        container,
        file,
        component,
        roots: Roots { copy, main: main.shape },
    };
    sync.layer(changes, copy, main.shape, None)
}

impl Sync<'_> {
    /// `generate-sync-shape-direct-recursive`.
    fn layer(&self, changes: &mut Changes, copy: &Arc<Shape>, main: &Arc<Shape>, parent: Option<ParentChange<'_>>) -> Result<()> {
        let container = self.container;
        let placed = reposition(main, self.roots.main, self.roots.copy)?;
        let keeps_place = touched_group(copy, kw::GEOMETRY_GROUP);
        let follows = match parent {
            Some(parent) if keeps_place => Some(follow::modifiers(copy, parent)?).filter(|modifiers| !modifiers.is_empty()),
            _ => None,
        };
        let mut after = if keeps_place { copy.as_ref().clone() } else { placed.clone() };
        if let Some(modifiers) = &follows {
            modifiers.apply(&mut after)?;
        }
        let gap = corner(&after)?.minus(corner(&placed)?);

        update_attributes(changes, container, copy, &placed)?;
        if let Some(modifiers) = follows {
            update_geometry(changes, container, &[copy.id()], |shape| modifiers.apply(shape))?;
        }
        if has_layout(main, kw::FLEX) {
            flex::update_children(changes, container, copy, main, self.file, self.component)?;
        }

        let change = ParentChange { before: copy, after: &after };
        self.children(changes, copy, main, change, gap)?;
        if has_layout(copy, kw::GRID) {
            grid::update_cells(changes, copy, main, self.file, self.component)?;
        }
        Ok(())
    }

    fn children(
        &self,
        changes: &mut Changes,
        copy: &Arc<Shape>,
        main: &Arc<Shape>,
        change: ParentChange<'_>,
        gap: crate::value::Point,
    ) -> Result<()> {
        if copy.children().is_empty() && main.children().is_empty() {
            return Ok(());
        }
        let Self { files, container, roots, .. } = *self;
        let mains = find_main_container(files, &container.objects, copy, main, self.file, self.component);
        let mains = mains.ok_or_else(|| Refused::new("the component of a main is not in any file"))?;
        let in_copy = children(&container.objects, copy)?;
        let in_main = children(mains, main)?;
        let place = |list: &[&Arc<Shape>], shape: &Arc<Shape>| list.iter().position(|other| other.id() == shape.id()).unwrap_or(0);
        let fixed = touched_group(copy, kw::SHAPES_GROUP);
        for step in compare(files, &container.objects, mains, &in_copy, &in_main) {
            match step {
                Step::OnlyInCopy(_) | Step::OnlyInMain(_) if fixed => {}
                Step::OnlyInCopy(copy) => layers::remove(changes, container, copy)?,
                Step::OnlyInMain(main) => layers::add(changes, container, main, mains, place(&in_main, main), roots)?,
                Step::Both { copy, main } => self.layer(changes, copy, main, Some(change))?,
                Step::Swapped { copy, main } => follow_parent(changes, container, copy, change, |followed| {
                    if touched_group(copy, kw::GEOMETRY_GROUP) {
                        return Ok(crate::value::Point::new(0.0, 0.0));
                    }
                    Ok(distance(followed, &reposition(main, roots.main, roots.copy)?)?.plus(gap))
                })?,
                Step::Moved { copy, main } => {
                    layers::move_in_parent(changes, container, copy, place(&in_copy, copy), place(&in_main, main))?;
                }
            }
        }
        Ok(())
    }
}

/// `get-direct-children`.
fn children<'a>(objects: &'a Objects, shape: &Shape) -> Result<Vec<&'a Arc<Shape>>> {
    let children: Option<Vec<_>> = shape.children().iter().map(|id| objects.get(*id)).collect();
    children.ok_or_else(|| Refused::new("a layer has a child that is not in the page"))
}
