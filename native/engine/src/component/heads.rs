// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The component that a layer is in, going up. From `app.common.types.container`.

use std::sync::Arc;

use super::{in_copy, is_head, is_root_of_component};
use crate::model::Objects;
use crate::model::tree::{is_root, with_parents};
use crate::value::Shape;

fn parent<'a>(objects: &'a Objects, shape: &Shape) -> Option<&'a Arc<Shape>> {
    objects.get(shape.parent_id()?)
}

/// `get-component-shape`: the top of the component. With `main` also from the inside of a main.
pub fn component_shape<'a>(objects: &'a Objects, shape: &'a Arc<Shape>, main: bool) -> Option<&'a Arc<Shape>> {
    let mut shape = shape;
    loop {
        if is_root(shape) {
            return None;
        }
        if is_root_of_component(shape) {
            return Some(shape);
        }
        if !in_copy(shape) && !main {
            return None;
        }
        let parent = parent(objects, shape);
        if is_head(shape) && !parent.is_some_and(|parent| in_copy(parent)) {
            return Some(shape);
        }
        shape = parent?;
    }
}

/// `get-head-shape`: the nearest head, this layer included.
pub fn head_shape<'a>(objects: &'a Objects, shape: &'a Arc<Shape>) -> Option<&'a Arc<Shape>> {
    let mut shape = shape;
    loop {
        if is_root(shape) {
            return None;
        }
        if is_head(shape) {
            return Some(shape);
        }
        if !in_copy(shape) {
            return None;
        }
        shape = parent(objects, shape)?;
    }
}

/// `get-parent-heads`: from the top one to the nearest, this layer included.
pub fn parent_heads<'a>(objects: &'a Objects, shape: &Shape) -> Vec<&'a Arc<Shape>> {
    let mut heads: Vec<_> = with_parents(objects, shape.id()).filter(|shape| is_head(shape)).collect();
    heads.reverse();
    heads
}

/// `get-parent-copy-heads`: the same without the mains.
pub fn parent_copy_heads<'a>(objects: &'a Objects, shape: &Shape) -> Vec<&'a Arc<Shape>> {
    let mut heads = parent_heads(objects, shape);
    heads.retain(|shape| in_copy(shape));
    heads
}
