// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Where the main of a copy is: in this file or in a library, and in which component. From `app.common.types.file`.

use std::sync::Arc;

use crate::cljs::Uuid;
use crate::component::{component_of, file_of, head_shape, is_main, is_main_of, parent_copy_heads, parent_heads, swap_slot};
use crate::model::tree::child;
use crate::model::{Component, File, Files, Objects};
use crate::value::Shape;

/// A layer of a main, with the file and the layers where it is.
#[derive(Clone, Copy)]
pub struct Found<'a> {
    pub shape: &'a Arc<Shape>,
    pub objects: &'a Objects,
}

/// The component of a head, also a deleted one.
pub fn component_of_head<'a>(files: &'a Files, head: &Shape, include_deleted: bool) -> Option<(&'a File, &'a Component)> {
    let file = files.get(&file_of(head)?)?;
    Some((file, file.component(component_of(head)?, include_deleted)?))
}

/// `get-component-shape`: a layer of a component by its id.
pub fn component_layer<'a>(file: &'a File, component: &Component, id: Uuid) -> Option<Found<'a>> {
    let objects = &file.container_of(component)?.objects;
    let shape = if component.deleted {
        objects.get(id)
    } else {
        child(objects, component.main_id?, id)
    };
    Some(Found { shape: shape?, objects })
}

/// `get-ref-shape`.
pub fn ref_shape<'a>(file: &'a File, component: &Component, shape: &Shape) -> Option<Found<'a>> {
    component_layer(file, component, shape.shape_ref()?)
}

/// `find-ref-shape`, with the deleted components: the main of a layer in the first component above that has it.
pub fn find_ref_shape<'a>(files: &'a Files, objects: &Objects, shape: &Shape) -> Option<Found<'a>> {
    shape.shape_ref()?;
    parent_heads(objects, shape).into_iter().find_map(|head| {
        let (file, component) = component_of_head(files, head, true)?;
        ref_shape(file, component, shape)
    })
}

/// `direct-copy?`: whether this is the nearest component that has the main of the layer.
pub fn direct_copy(files: &Files, objects: &Objects, shape: &Shape, component: Option<Uuid>) -> bool {
    let nearest = parent_copy_heads(objects, shape).into_iter().find_map(|head| {
        let (file, component) = component_of_head(files, head, true)?;
        ref_shape(file, component, shape).map(|_| component.id)
    });
    nearest == component
}

/// `find-swap-slot`: the piece that was there before a swap, in this copy or in any of its mains.
pub fn find_swap_slot(files: &Files, objects: &Objects, shape: &Arc<Shape>) -> Option<Uuid> {
    let mut seen = Vec::new();
    let mut now = Found { shape, objects };
    loop {
        let id = now.shape.id();
        if seen.contains(&id) {
            return None;
        }
        if let Some(slot) = swap_slot(now.shape) {
            return Some(slot);
        }
        let Some(main) = find_ref_shape(files, now.objects, now.shape) else {
            return Some(id);
        };
        if let Some(slot) = swap_slot(main.shape) {
            return Some(slot);
        }
        if is_main(main.shape) {
            return Some(id);
        }
        seen.push(id);
        now = main;
    }
}

/// `match-swap-slot?`.
pub fn match_swap_slot(files: &Files, main: Found<'_>, copy: Found<'_>) -> bool {
    let of_main = find_swap_slot(files, main.objects, main.shape);
    let of_copy = find_swap_slot(files, copy.objects, copy.shape);
    of_copy.is_some() && (of_main == of_copy || of_copy == Some(main.shape.id()))
}

/// Whether a layer of a main goes with one of a copy: it is its main, or the place of what it was swapped for.
pub fn matches(files: &Files, main: Found<'_>, copy: Found<'_>) -> bool {
    is_main_of(main.shape, copy.shape) || match_swap_slot(files, main, copy)
}

/// `find-main-container` of `app.common.logic.libraries`: the layers among which the main is, going up by the components that the copy is in.
pub fn find_main_container<'a>(
    files: &'a Files,
    copies: &Objects,
    copy: &Arc<Shape>,
    main: &Shape,
    file: &'a File,
    component: &'a Component,
) -> Option<&'a Objects> {
    let (mut head, mut file, mut component) = (copy, file, component);
    loop {
        if let Some(container) = file.container_of(component)
            && container.objects.contains(main.id())
        {
            return Some(&container.objects);
        }
        head = head_shape(copies, copies.get(head.parent_id()?)?)?;
        (file, component) = component_of_head(files, head, true)?;
    }
}
