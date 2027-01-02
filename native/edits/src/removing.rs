// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Layers that go away: the operation `remove`, with `delete-shapes` of the page.

use anyhow::{Context, Result, bail};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::component::{has_any_layout, has_layout, in_copy, is_absolute};
use penpot_sync_engine::model::tree::{children_ids, parent_ids, with_children_ids};
use penpot_sync_engine::model::{Action, Change, ContainerId, Objects};
use penpot_sync_engine::value::{Shape, Value};
use rustc_hash::FxHashSet;

use crate::commit::By;
use crate::dangling::dangling_copies;
use crate::session::Session;
use crate::watch::Watch;

impl<W: Watch> Session<'_, W> {
    /// All of them are looked at before the first one goes.
    pub(crate) fn remove(&mut self, ids: &[String]) -> Result<()> {
        if ids.is_empty() {
            bail!("say the layer");
        }
        let mut layers = Vec::new();
        for id in ids {
            let id = self.layer(id)?;
            check_copy(self.open.now(), id)?;
            layers.push(id);
        }
        for id in layers {
            if !self.open.now().contains(id) {
                bail!("a layer and one that is inside of it, in the same remove, is not done yet");
            }
            self.remove_layer(id)?;
        }
        Ok(())
    }

    /// `delete-shapes`
    fn remove_layer(&mut self, id: Uuid) -> Result<()> {
        let page = self.open.page;
        let objects = self.open.now();
        let parents = parent_ids(objects, id);
        let mut changes = Vec::new();
        self.take_out(page, &[id], false, &mut changes)?;
        let gone: FxHashSet<Uuid> = with_children_ids(objects, id).into_iter().collect();
        let pages: Vec<(Uuid, &Objects)> = self.open.pages.iter().map(|page| (page.id, &page.objects)).collect();
        for (at, roots) in dangling_copies(&pages, page, id, &gone) {
            self.take_out(at, &roots, true, &mut changes)?;
        }
        let group = self.history.new_group();
        self.commit_changes(By::Edit, group, &changes)?;
        self.fix_sizes(&parents)?;
        self.lay_out_later(None, parents);
        Ok(())
    }

    /// `generate-delete-shapes`, for what only takes layers away.
    fn take_out(&self, page: usize, ids: &[Uuid], untouched: bool, changes: &mut Vec<Change>) -> Result<()> {
        let objects = &self.open.pages[page].objects;
        let container = ContainerId::Page(self.open.pages[page].id);
        let chosen: FxHashSet<Uuid> = ids.iter().copied().collect();
        let is_inside = |id: &Uuid| parent_ids(objects, *id).iter().any(|parent| chosen.contains(parent));
        let roots: Vec<Uuid> = ids.iter().copied().filter(|id| ids.len() == 1 || !is_inside(id)).collect();
        let mut inside: Vec<Uuid> = roots.iter().flat_map(|id| children_ids(objects, *id)).collect();
        inside.reverse();
        check(objects, &roots, &inside)?;
        self.check_page(page, &roots)?;
        let inside = inside.into_iter().map(|id| (id, true));
        for (id, ignore_touched) in inside.chain(roots.into_iter().map(|id| (id, untouched))) {
            let action = Action::Delete { id, ignore_touched };
            changes.push(Change { container, action });
        }
        Ok(())
    }

    /// What the page itself says of the layers that go.
    fn check_page(&self, page: usize, roots: &[Uuid]) -> Result<()> {
        let page = self.in_page(self.open.pages[page].id);
        for (list, key) in [("flows", "starting-frame"), ("guides", "frame-id")] {
            let list = page.get(Keyword::new(list));
            let mut boards = list
                .as_map()
                .into_iter()
                .flat_map(|map| map.iter())
                .map(|(_, one)| one.get(Keyword::new(key)));
            if boards.any(|board| board.as_uuid().is_some_and(|board| roots.contains(&board))) {
                bail!("taking away a board where a flow starts, or that has a guide, is not done yet");
            }
        }
        Ok(())
    }

    /// `fix-hug-parents-sizing`
    fn fix_sizes(&mut self, parents: &[Uuid]) -> Result<()> {
        let group = self.history.new_group();
        let page = self.open.page;
        self.commit(By::Edit, group, |session| {
            let objects = &mut session.open.pages[page].objects;
            for id in parents {
                let Some(parent) = objects.get(*id) else { continue };
                for size in collapsed(objects, parent) {
                    objects.update(*id, |parent| parent.set(size, Keyword::new("fix")));
                }
            }
            session.open.stage.update(objects)
        })
    }
}

/// `checkRemove` of the program.
fn check_copy(objects: &Objects, id: Uuid) -> Result<()> {
    let layer = objects.get(id).context("the layer is not there")?;
    if id == Uuid::ZERO {
        bail!("the root of a page cannot go");
    }
    let parents = parent_ids(objects, id);
    if !parents.iter().filter_map(|id| objects.get(*id)).any(|parent| in_copy(parent)) {
        return Ok(());
    }
    if layer.get(kw::HIDDEN).truthy() {
        bail!("the layer is inside a copy and already hidden: Penpot only hides the layers of a copy, so it cannot be removed");
    }
    bail!("the layer is inside a copy: Penpot would hide it, and that is not done yet")
}

fn is_kind(shape: &Shape, kind: &str) -> bool {
    shape.kind().is_some_and(|known| known.name() == kind)
}

/// Refuses what takes more with it than the layers.
fn check(objects: &Objects, roots: &[Uuid], inside: &[Uuid]) -> Result<()> {
    for id in roots {
        for parent in parent_ids(objects, *id).iter().filter_map(|id| objects.get(*id)) {
            if is_kind(parent, "group") || is_kind(parent, "bool") {
                bail!("taking a layer out of a group is not done yet");
            }
            if parent.get(Keyword::new("is-variant-container")).truthy() && parent.children().iter().all(|child| roots.contains(child)) {
                bail!("taking away all the variants is not done yet");
            }
        }
        let parent = objects.get(*id).and_then(|layer| objects.get(layer.parent_id()?));
        if parent.is_some_and(|parent| has_layout(parent, kw::GRID)) {
            bail!("taking a layer out of a grid is not done yet");
        }
    }
    let mut gone = roots.iter().chain(inside).filter_map(|id| objects.get(*id));
    if gone.any(|layer| layer.get(kw::MAIN_INSTANCE).truthy()) {
        bail!("taking away the main of a component is not done yet");
    }
    let goes = |interaction: &Value| {
        let destination = interaction.get(Keyword::new("destination")).as_uuid();
        destination.is_some_and(|id| roots.contains(&id))
    };
    let mut layers = objects.ids().filter_map(|id| objects.get(id));
    if layers.any(|layer| layer.get(kw::INTERACTIONS).items().is_some_and(|all| all.iter().any(goes))) {
        bail!("taking away a board where an interaction goes is not done yet");
    }
    Ok(())
}

/// `change-h-sizing?` and `change-v-sizing?`: the sides of a board that follow its children, while these follow the board.
fn collapsed(objects: &Objects, parent: &Shape) -> Vec<Keyword> {
    let children = parent.children().iter().filter_map(|id| objects.get(*id));
    let children: Vec<_> = children.filter(|child| !is_absolute(child)).collect();
    if children.is_empty() || !has_any_layout(parent) {
        return Vec::new();
    }
    let is = |shape: &Shape, key: Keyword, name: &str| shape.get(key).as_keyword().is_some_and(|value| value.name() == name);
    let direction = parent.get(kw::LAYOUT_FLEX_DIR).as_keyword().map_or("", Keyword::name);
    let grid = has_layout(parent, kw::GRID);
    let sides = [
        (kw::LAYOUT_ITEM_H_SIZING, direction.starts_with("row"), direction.starts_with("column")),
        (kw::LAYOUT_ITEM_V_SIZING, direction.starts_with("column"), direction.starts_with("row")),
    ];
    let collapses = |(size, along, across): &(Keyword, bool, bool)| {
        let mut fills = children.iter().map(|child| is(child, *size, "fill"));
        let all = if grid || *along {
            fills.any(|fills| fills)
        } else {
            *across && fills.all(|fills| fills)
        };
        all && is(parent, *size, "auto")
    };
    sides.iter().filter(|side| collapses(side)).map(|(size, ..)| *size).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A board that follows its two children, and only the first one has this width.
    fn board(direction: &str, width: &str) -> Vec<Keyword> {
        let mut objects = Objects::default();
        for (id, width) in [(2, width), (3, "fix")] {
            let mut layer = Shape::default();
            layer.set(kw::ID, Uuid::numbered(id));
            layer.set(kw::TYPE, kw::FRAME);
            layer.set(kw::LAYOUT_ITEM_H_SIZING, Keyword::new(width));
            objects.set(Uuid::numbered(id), layer);
        }
        let mut shape = Shape::default();
        shape.set(kw::ID, Uuid::numbered(1));
        shape.set(kw::TYPE, kw::FRAME);
        shape.set(kw::LAYOUT, kw::FLEX);
        shape.set(kw::LAYOUT_FLEX_DIR, Keyword::new(direction));
        shape.set(kw::LAYOUT_ITEM_H_SIZING, Keyword::new("auto"));
        shape.set(kw::LAYOUT_ITEM_V_SIZING, Keyword::new("auto"));
        shape.set(kw::SHAPES, Value::vector([2, 3].map(|id| Uuid::numbered(id).into()).to_vec()));
        collapsed(&objects, &shape)
    }

    #[test]
    fn a_board_stops_following_children_that_fill_it() {
        assert_eq!(board("row", "fill"), [kw::LAYOUT_ITEM_H_SIZING]);
        assert!(board("column", "fill").is_empty());
        assert!(board("row", "fix").is_empty());
    }
}
