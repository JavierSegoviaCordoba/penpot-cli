// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What a layer is in a component: a main, a copy, the head of one. From `app.common.types.component`.

mod attributes;
mod heads;
mod touched;

pub use attributes::{FLEX_CHILD, all_synced, sync_group, synced, updatable};
pub use heads::{component_shape, head_shape, parent_copy_heads, parent_heads};
pub use touched::{normal_touched_groups, swap_slot, touch, touched, touched_group};

use crate::cljs::{Uuid, kw};
use crate::value::{Shape, Value};

/// `instance-root?`: the head of a component that is not inside of another.
pub fn is_root_of_component(shape: &Shape) -> bool {
    matches!(shape.get(kw::COMPONENT_ROOT), Value::Bool(true))
}

/// `instance-head?`.
pub fn is_head(shape: &Shape) -> bool {
    !shape.get(kw::COMPONENT_ID).is_nil()
}

/// `subcopy-head?`.
pub fn is_nested_copy_head(shape: &Shape) -> bool {
    is_head(shape) && shape.get(kw::COMPONENT_ROOT).is_nil() && in_copy(shape)
}

/// `in-component-copy?`.
pub fn in_copy(shape: &Shape) -> bool {
    shape.shape_ref().is_some()
}

/// `main-instance?`.
pub fn is_main(shape: &Shape) -> bool {
    matches!(shape.get(kw::MAIN_INSTANCE), Value::Bool(true))
}

/// `is-main-of?`.
pub fn is_main_of(main: &Shape, copy: &Shape) -> bool {
    copy.shape_ref() == Some(main.id())
}

pub fn component_of(shape: &Shape) -> Option<Uuid> {
    shape.get(kw::COMPONENT_ID).as_uuid()
}

pub fn file_of(shape: &Shape) -> Option<Uuid> {
    shape.get(kw::COMPONENT_FILE).as_uuid()
}

/// `app.common.types.shape.layout/flex-layout?` and `grid-layout?`.
pub fn has_layout(shape: &Shape, layout: crate::cljs::Keyword) -> bool {
    shape.kind() == Some(kw::FRAME) && shape.get(kw::LAYOUT).as_keyword() == Some(layout)
}

/// `any-layout?`.
pub fn has_any_layout(shape: &Shape) -> bool {
    has_layout(shape, kw::FLEX) || has_layout(shape, kw::GRID)
}

/// `position-absolute?`: it is not in the layout of its parent.
pub fn is_absolute(shape: &Shape) -> bool {
    shape.has(kw::LAYOUT_ITEM_ABSOLUTE) || shape.has(kw::HIDDEN)
}
