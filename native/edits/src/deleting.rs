// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! All that goes away with a layer: `generate-delete-shapes` of `app.common.logic.shapes`.

use std::sync::Arc;

use anyhow::{Context, Result};
use penpot_sync_engine::apply::resize_parents;
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::component::component_of;
use penpot_sync_engine::model::tree::{children_ids, parent_ids};
use penpot_sync_engine::model::{Action, Change, Container, ContainerId, Objects};
use penpot_sync_engine::sync::Changes;
use penpot_sync_engine::value::{Shape, Value};
use rustc_hash::FxHashSet;

use crate::dangling::{dangling_copies, walk};
use crate::data::take_from;
use crate::properties::key;
use crate::session::Session;
use crate::watch::Watch;

/// What goes away, still without doing it.
#[derive(Default)]
pub struct Deletion {
    pub changes: Vec<Change>,
    components: Vec<Uuid>,
    /// The flows and the guides: the page, the list and the id.
    of_pages: Vec<(Uuid, &'static str, Uuid)>,
}

/// What somebody asked for, or the copies that lose what their main does not have any more.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Why {
    Asked,
    Dangling,
}

fn is_kind(shape: &Shape, kinds: &[&str]) -> bool {
    shape.kind().is_some_and(|known| kinds.contains(&known.name()))
}

/// The groups and the boards of variants that are left without anything inside: `find-all-empty-parents`.
fn empty_parents(objects: &Objects, parents: &[Uuid], gone: &[Uuid]) -> Vec<Uuid> {
    let goes_when_empty = |layer: &Shape| is_kind(layer, &["group", "bool"]) || layer.get(key("is-variant-container")).truthy();
    let mut empty: Vec<Uuid> = Vec::new();
    loop {
        let leaves = |id: &Uuid| empty.contains(id) || gone.contains(id);
        let is_empty = |id: &Uuid| {
            let layer = objects.get(*id);
            layer.is_some_and(|layer| goes_when_empty(layer) && layer.children().iter().all(leaves))
        };
        let found = walk(parents.iter().copied().filter(is_empty), |id| id.hash_code());
        if found.len() == empty.len() {
            return found;
        }
        empty = found;
    }
}

/// An interaction that goes to one of these boards.
fn goes_to(interaction: &Value, boards: &[Uuid]) -> bool {
    const GO: [&str; 4] = ["navigate", "open-overlay", "toggle-overlay", "close-overlay"];
    let action = interaction.get(key("action-type")).as_keyword();
    let destination = interaction.get(key("destination")).as_uuid();
    action.is_some_and(|action| GO.contains(&action.name())) && destination.is_some_and(|id| boards.contains(&id))
}

/// The layers of a container that are not there any more: what the page sees when it keeps on making changes.
fn lose_interactions(changes: &mut Changes, objects: &Objects, boards: &[Uuid]) -> Result<()> {
    let list = key("interactions");
    let goes = |shape: &Shape| {
        let all = shape.get(list);
        all.items().is_some_and(|all| all.iter().any(|one| goes_to(one, boards)))
    };
    let from: Vec<Uuid> = objects.ids().filter(|id| objects.get(*id).is_some_and(|layer| goes(layer))).collect();
    changes.update(&from, false, |layer| {
        let left = layer.get(list).items().unwrap_or_default().to_vec();
        let left = left.into_iter().filter(|one| !goes_to(one, boards)).collect();
        layer.set(list, Value::vector(left));
        Ok(())
    })?;
    Ok(())
}

/// `resize-parents`: the groups measure what is left in them.
fn resize(changes: &mut Changes, parents: &[Uuid]) -> Result<()> {
    let mut after = changes.container().objects;
    let changed = resize_parents(&mut after, parents)?;
    for id in changed {
        let Some(new) = after.get(id).cloned() else { continue };
        changes.update(&[id], true, |layer| {
            *layer = new.as_ref().clone();
            Ok(())
        })?;
    }
    Ok(())
}

impl<W: Watch> Session<'_, W> {
    /// `delete-shapes` of a layer of the page that is open.
    pub(crate) fn deletion(&self, id: Uuid) -> Result<Deletion> {
        let mut gone = Deletion::default();
        self.delete_in(self.open.page, &[id], Why::Asked, &mut gone)?;
        Ok(gone)
    }

    fn delete_in(&self, page: usize, asked: &[Uuid], why: Why, gone: &mut Deletion) -> Result<()> {
        let objects = &self.open.pages[page].objects;
        let container = ContainerId::Page(self.open.pages[page].id);
        let chosen: FxHashSet<Uuid> = asked.iter().copied().collect();
        // `clean-loops`
        let is_inside = |id: &Uuid| parent_ids(objects, *id).iter().any(|parent| chosen.contains(parent));
        let roots: Vec<Uuid> = asked.iter().copied().filter(|id| !is_inside(id)).collect();
        let mut parents: Vec<Uuid> = Vec::new();
        for parent in roots.iter().flat_map(|id| parent_ids(objects, *id)) {
            if !parents.contains(&parent) {
                parents.push(parent);
            }
        }
        let mut inside: Vec<Uuid> = roots.iter().flat_map(|id| children_ids(objects, *id)).collect();
        inside.reverse();
        let empty = match why {
            Why::Asked => empty_parents(objects, &parents, &roots),
            Why::Dangling => Vec::new(),
        };

        self.data_of(page, &roots, gone);
        let mains = roots.iter().chain(&inside).filter_map(|id| objects.get(*id));
        let mains = mains.filter(|layer| layer.get(kw::MAIN_INSTANCE).truthy());
        let mains = mains.filter(|layer| layer.get(kw::COMPONENT_FILE).as_uuid() == Some(self.open.id));
        gone.components.extend(mains.filter_map(|layer| component_of(layer)));

        let mut changes = Changes::new(&Container {
            id: container,
            objects: objects.clone(),
        });
        let all = inside.iter().map(|id| (*id, true));
        let all = all.chain(roots.iter().map(|id| (*id, why == Why::Dangling)));
        for (id, ignore_touched) in all.chain(empty.iter().map(|id| (*id, false))) {
            changes.redo(Action::Delete { id, ignore_touched });
        }
        changes.apply()?;

        // The copies of this page go between the layers and what is measured again, as Penpot does it.
        let mut others = Vec::new();
        if why == Why::Asked {
            let all: Vec<Uuid> = roots.iter().chain(&inside).chain(&empty).copied().collect();
            let pages: Vec<(Uuid, &Objects)> = self.open.pages.iter().map(|page| (page.id, &page.objects)).collect();
            others = dangling_copies(&pages, page, &all);
        }
        let mut dangling = Deletion::default();
        for (at, roots) in others {
            self.delete_in(at, &roots, Why::Dangling, &mut dangling)?;
        }
        let here = dangling.changes.iter().filter(|change| change.container == container);
        here.for_each(|change| changes.redo(change.action.clone()));
        changes.apply()?;
        dangling.changes.retain(|change| change.container != container);

        resize(&mut changes, &parents)?;
        // A group whose mask goes still says that it has one: Penpot looks for them, and then forgets what it found.
        lose_interactions(&mut changes, objects, &roots)?;

        gone.changes.extend(changes.into_lists().0);
        gone.changes.append(&mut dangling.changes);
        gone.components.append(&mut dangling.components);
        gone.of_pages.append(&mut dangling.of_pages);
        Ok(())
    }

    /// The flows that start in these boards, and their guides.
    fn data_of(&self, page: usize, boards: &[Uuid], gone: &mut Deletion) {
        let id = self.open.pages[page].id;
        let page = self.in_page(id);
        for (name, board) in [("flows", "starting-frame"), ("guides", "frame-id")] {
            let list = page.get(key(name));
            for (one, value) in list.as_map().into_iter().flat_map(|map| map.iter()) {
                let of_these = value.get(key(board)).as_uuid().is_some_and(|board| boards.contains(&board));
                if let Some(one) = one.as_uuid().filter(|_| of_these) {
                    gone.of_pages.push((id, name, one));
                }
            }
        }
    }

    /// The components keep what they were, so they go before their layers.
    pub(crate) fn leave_data(&mut self, gone: &Deletion) -> Result<()> {
        self.put_layers();
        let file = self.open.files.get_mut(&self.open.id).context("the file is not there")?;
        let file = Arc::make_mut(file);
        for id in &gone.components {
            file.delete_component(*id)?;
        }
        if gone.of_pages.is_empty() {
            return Ok(());
        }
        self.change_data(|data| {
            for (page, list, id) in &gone.of_pages {
                let path: [Value; 4] = [kw::PAGES_INDEX.into(), (*page).into(), Keyword::new(list).into(), (*id).into()];
                take_from(data, &path);
                // The last one takes its list with it.
                let left = data.get(kw::PAGES_INDEX);
                let left = left.as_map().map(|pages| pages.get(*page).get(Keyword::new(list)));
                if left.as_ref().and_then(Value::as_map).is_some_and(|left| left.is_empty()) {
                    take_from(data, &path[..3]);
                }
            }
            Ok(())
        })
    }
}
