// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Another component in the place of a copy, with what a person had changed in it: `component-swap` of `app.main.data.workspace.libraries`, without the
//! layout that comes after it.

mod allowed;
mod geometry;
mod keeping;
mod making;
mod outer;
mod overrides;
mod paths;
mod refs;
mod related;
mod removing;
mod steps;
mod text;

use rustc_hash::FxHashSet;

use crate::cljs::{Keyword, Uuid, kw};
use crate::component::component_of;
use crate::model::tree::{children_ids, position_on_parent, with_children_ids, with_parents};
use crate::model::{Change, ContainerId, File, Files, Objects};
use crate::refused::{Refused, Result};
use crate::value::Shape;
use making::Making;
use removing::Removing;
use steps::Steps;

/// What is asked.
#[derive(Clone, Copy, Debug)]
pub struct Swap {
    /// The file with the copy, and its page.
    pub file: Uuid,
    pub page: Uuid,
    /// The head of the copy. The new one has the same id.
    pub copy: Uuid,
    /// The file of the other component: this one, or a library.
    pub library: Uuid,
    pub component: Uuid,
    /// `keep-touched?`: what a person had changed in the copy goes to the layers of the new one that are the same by kind and name.
    pub keeps_touched: bool,
}

#[derive(Debug)]
pub struct Swapped {
    pub changes: Vec<Change>,
    /// What has to be laid out after them, for `:layout/update`.
    pub boards: Vec<Uuid>,
    /// The new texts whose box follows what they say.
    pub texts: Vec<Uuid>,
}

/// `component-swap-nesting-loop?`: whether the component would be inside of itself. Nobody makes such a swap.
pub fn is_loop(objects: &Objects, copy: &Shape, library: &File, component: Uuid) -> bool {
    let Some(known) = library.component(component, true) else { return false };
    let (Some(mains), Some(main), Some(parent)) = (library.container_of(known), known.main_id, copy.parent_id()) else {
        return false;
    };
    let inside = with_children_ids(&mains.objects, main).into_iter().filter_map(|id| mains.objects.get(id));
    let inside: FxHashSet<Uuid> = inside.filter_map(|layer| component_of(layer)).collect();
    with_parents(objects, parent).any(|layer| component_of(layer).is_some_and(|component| inside.contains(&component)))
}

/// `files`: the file as it is now, and its libraries.
pub fn swap(files: &Files, asked: &Swap) -> Result<Swapped> {
    let missing = |what: &str| Refused::new(format!("{what} of a swap is not there"));
    let page = files.get(&asked.file).and_then(|file| file.page(asked.page));
    let page = page.ok_or_else(|| missing("the page"))?;
    let copy = page.objects.get(asked.copy).ok_or_else(|| missing("the copy"))?;
    let library = files.get(&asked.library).ok_or_else(|| missing("the library"))?;
    let index = position_on_parent(&page.objects, asked.copy);

    let outer = if asked.keeps_touched {
        outer::swaps(files, &page.objects, copy)
    } else {
        Default::default()
    };
    let stays = |id: Uuid| {
        let swapped = || page.objects.get(id).is_some_and(|layer| crate::component::swap_slot(layer).is_some());
        asked.keeps_touched && (swapped() || outer.contains_key(&id))
    };
    let mut steps = Steps::new(page);
    let removing = Removing {
        id: asked.copy,
        stays: &stays,
        keeps_mask: true,
    };
    let mut boards = removing.add_to(&mut steps)?;
    let new = Making {
        files,
        page,
        copy,
        library,
        component: asked.component,
        index,
    }
    .add_to(&mut steps)?;

    let mut layers = vec![asked.copy];
    layers.extend(children_ids(&steps.objects, asked.copy));
    let grows = |id: &Uuid| {
        let layer = steps.objects.get(*id);
        layer.is_some_and(|layer| layer.kind() == Some(kw::TEXT) && layer.get(kw::GROW_TYPE).as_keyword() != Some(Keyword::new("fixed")))
    };
    let texts = layers.iter().copied().filter(grows).collect();
    if asked.keeps_touched {
        boards.extend(keeping::keep_touched(&mut steps, files, page, copy, &new, &outer)?);
    }
    boards.extend(layers);
    // `without-root-board`: the root lays out nothing.
    boards.retain(|id| *id != Uuid::ZERO);
    let container = ContainerId::Page(asked.page);
    let changes = steps.into_actions().into_iter().map(|action| Change { container, action });
    Ok(Swapped {
        changes: changes.collect(),
        boards,
        texts,
    })
}

#[cfg(test)]
mod tests;
