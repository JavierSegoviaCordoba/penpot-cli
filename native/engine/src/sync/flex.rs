// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What the layers of a flex board say of their place in it: `update-flex-child-copy-attrs`.

use super::builder::Changes;
use super::find::{component_layer, ref_shape};
use crate::cljs::{Keyword, kw};
use crate::component::{FLEX_CHILD, swap_slot, sync_group, touched_group};
use crate::model::{Component, Container, File};
use crate::refused::Result;
use crate::value::Shape;

/// `propagate-attrs`.
fn propagate(copy: &mut Shape, main: &Shape, attributes: &[Keyword]) {
    for attribute in attributes {
        let group = sync_group(main.kind(), *attribute).or_else(|| sync_group(copy.kind(), *attribute));
        if !group.is_some_and(|group| touched_group(copy, group)) {
            copy.set(*attribute, main.get(*attribute));
        }
    }
}

pub fn update_children(changes: &mut Changes, container: &Container, copy: &Shape, main: &Shape, file: &File, component: &Component) -> Result<()> {
    let mut own = Changes::new(container);
    own.update(&[copy.id()], true, |shape| {
        for sizing in [kw::LAYOUT_ITEM_H_SIZING, kw::LAYOUT_ITEM_V_SIZING] {
            if [kw::AUTO, kw::FIX].map(Some).contains(&main.get(sizing).as_keyword()) {
                propagate(shape, main, &[sizing]);
            }
        }
        Ok(())
    })?;
    own.update(copy.children(), true, |child| {
        let swapped = || component_layer(file, component, swap_slot(child)?);
        if let Some(main) = ref_shape(file, component, child).or_else(swapped) {
            propagate(child, main.shape, &FLEX_CHILD);
        }
        Ok(())
    })?;
    changes.concat(own);
    Ok(())
}
