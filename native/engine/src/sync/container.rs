// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Goes over the layers of a page that use the library: `generate-sync-container`.

use std::cmp::Reverse;
use std::collections::VecDeque;

use super::builder::Changes;
use super::text::sync_typographies;
use super::{Assets, Task, component};
use crate::assets::colors::{sync_colors, uses_library_color, uses_library_colors};
use crate::assets::typographies::{uses_library_typographies, uses_library_typography};
use crate::cljs::{Uuid, kw};
use crate::component::{component_of, file_of};
use crate::model::tree::parent_ids;
use crate::model::{Change, Container, Files};
use crate::refused::{Refused, Result};
use crate::value::Shape;

type Lists = (Vec<Change>, VecDeque<Change>);

pub fn sync_container(files: &Files, task: &Task, assets: Assets, container: &Container) -> Result<Lists> {
    let objects = &container.objects;
    let linked = |id: Uuid| {
        let shape = objects.get(id).filter(|shape| uses(assets, task, shape))?;
        Some((id, Reverse(parent_ids(objects, shape.id()).len()), objects.place(id)))
    };
    let mut linked: Vec<_> = match (assets, task.asset) {
        // Most of the calls are for one component, and looking at every layer would be nearly all their time.
        (Assets::Components, Some(component)) => {
            let copies = files.get(&task.file).map(|file| file.copies_of(component, container.id));
            copies.unwrap_or_default().iter().filter_map(|id| linked(*id)).collect()
        }
        _ => objects.ids().filter_map(linked).collect(),
    };
    if linked.is_empty() {
        return Ok(Lists::default());
    }
    // The deepest first: a copy puts its swapped pieces in their place after their own sync.
    linked.sort_by_key(|(_, depth, place)| (*depth, *place));
    let library = files.get(&task.library).ok_or_else(|| Refused::new("the library is not there"))?;
    let colors = library.data(kw::COLORS);
    let mut changes = Changes::new(container);
    for (id, ..) in linked {
        changes.apply()?;
        let now = changes.container();
        if !now.objects.contains(id) {
            continue;
        }
        match assets {
            Assets::Components => component::sync_copy(&mut changes, files, &now, id)?,
            Assets::Colors => changes.update(&[id], false, |shape| {
                *shape = sync_colors(shape, library.id, &colors)?;
                Ok(())
            })?,
            Assets::Typographies => {
                if let Some(shape) = now.objects.get(id) {
                    sync_typographies(&mut changes, shape, library)?;
                }
            }
        }
    }
    Ok(changes.into_lists())
}

/// `uses-assets?`.
fn uses(assets: Assets, task: &Task, shape: &Shape) -> bool {
    match assets {
        Assets::Components => {
            let component = component_of(shape);
            component.is_some() && file_of(shape) == Some(task.library) && (task.asset.is_none() || task.asset == component)
        }
        Assets::Colors => match task.asset {
            Some(color) => uses_library_color(shape, task.library, color),
            None => uses_library_colors(shape, task.library),
        },
        Assets::Typographies => match task.asset {
            Some(typography) => uses_library_typography(shape, task.library, typography),
            None => uses_library_typographies(shape, task.library),
        },
    }
}
