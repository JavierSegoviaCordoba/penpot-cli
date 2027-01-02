// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A layer that goes to another board: `appendChild` and `insertChild` of the plugins, and `relocate-shapes` of the page.

use anyhow::{Context, Result, bail, ensure};
use penpot_sync_engine::apply::resize_parents;
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::component::{component_shape, has_any_layout, has_layout, in_copy, is_head, is_main, is_root_of_component};
use penpot_sync_engine::model::{Action, Objects, tree};
use penpot_sync_engine::sync::Changes;
use penpot_sync_engine::value::{Map, Shape, Value};

use crate::gridding::{Where, arrive_in_grid};
use crate::properties::key;
use crate::session::Session;
use crate::sizing::{collapsed_by, fixed_child};
use crate::watch::Watch;

/// `remove-layout-item-data`, for every layer.
const OF_A_LAYOUT: [&str; 9] = [
    "layout-item-margin",
    "layout-item-margin-type",
    "layout-item-max-h",
    "layout-item-min-h",
    "layout-item-max-w",
    "layout-item-min-w",
    "layout-item-align-self",
    "layout-item-absolute",
    "layout-item-z-index",
];

/// `unapply-layout-item-tokens`
const TOKENS_OF_A_LAYOUT: [&str; 8] = [
    "layout-item-min-w",
    "layout-item-max-w",
    "layout-item-min-h",
    "layout-item-max-h",
    "m1",
    "m2",
    "m3",
    "m4",
];

const SIDES: [Keyword; 2] = [kw::LAYOUT_ITEM_H_SIZING, kw::LAYOUT_ITEM_V_SIZING];

/// What the page looks at before a layer goes from one place to another.
struct Trip {
    id: Uuid,
    parent: Uuid,
    /// Nothing when the layer stays in its board.
    old: Option<Uuid>,
    /// The heads of the components that go with it, without the ones inside of another one.
    heads: Vec<Uuid>,
    /// Whether it goes inside of a component.
    in_component: bool,
    /// The main where each head was is not the one where it goes.
    other_main: Vec<Uuid>,
    deroot: Vec<Uuid>,
    reroot: Vec<Uuid>,
}

fn main_around(objects: &Objects, id: Uuid) -> Option<Uuid> {
    let mut around = tree::with_parents(objects, id);
    around.find(|layer| is_main(layer)).map(|layer| layer.id())
}

/// `get-instance-root`
fn root_around(objects: &Objects, id: Uuid) -> Option<Uuid> {
    let mut around = tree::with_parents(objects, id);
    around.find(|layer| is_root_of_component(layer)).map(|layer| layer.id())
}

/// `get-child-heads`
fn heads(objects: &Objects, id: Uuid, found: &mut Vec<Uuid>) {
    let Some(layer) = objects.get(id) else { return };
    if is_head(layer) {
        found.push(id);
    } else {
        layer.children().iter().for_each(|child| heads(objects, *child, found));
    }
}

impl Trip {
    fn new(objects: &Objects, id: Uuid, parent: Uuid) -> Result<Self> {
        let layer = objects.get(id).context("the layer is not there")?;
        let board = objects.get(parent).context("the board is not there")?;
        let old = layer.parent_id().filter(|old| *old != parent);
        let mut all = Vec::new();
        heads(objects, id, &mut all);
        let main = main_around(objects, parent);
        let other_main = all.iter().copied().filter(|head| main_around(objects, *head) != main).collect();
        let in_component = root_around(objects, parent).is_some();
        let top = component_shape(objects, board, true);
        let is_root = |id: &Uuid| objects.get(*id).is_some_and(|head| is_root_of_component(head));
        let below = |id: &Uuid| objects.get(*id).is_some_and(|head| head.get(kw::COMPONENT_ROOT).is_nil());
        Ok(Self {
            id,
            parent,
            old,
            deroot: all.iter().copied().filter(|head| in_component && is_root(head)).collect(),
            reroot: all.iter().copied().filter(|head| top.is_none() && below(head)).collect(),
            heads: all,
            in_component,
            other_main,
        })
    }
}

/// What is not done yet, or what Penpot does not do.
fn check(objects: &Objects, id: Uuid, parent: Uuid) -> Result<()> {
    let board = objects.get(parent).context("the board is not there")?;
    let holds = [kw::FRAME, kw::GROUP, kw::BOOL, kw::SVG_RAW];
    ensure!(
        board.kind().is_some_and(|kind| holds.contains(&kind)),
        "only a board or a group has layers inside"
    );
    ensure!(
        !tree::with_parents(objects, parent).any(|layer| layer.id() == id),
        "a layer cannot go inside of itself"
    );
    let copied = |from: Uuid| tree::with_parents(objects, from).any(|layer| in_copy(layer));
    let above = objects.get(id).and_then(|layer| layer.parent_id()).unwrap_or(Uuid::ZERO);
    ensure!(!copied(parent) && !copied(above), "the layers of a copy are the ones of its component");
    let variants = |id: Uuid| objects.get(id).is_some_and(|layer| layer.get(key("is-variant-container")).truthy());
    if variants(above) {
        bail!("a layer that goes out of the board of some variants is not done yet");
    }
    let is_group = |layer: &Shape| [kw::GROUP, kw::BOOL].iter().any(|kind| layer.kind() == Some(*kind));
    if above != parent && objects.get(above).is_some_and(|above| is_group(above)) {
        bail!("a layer that goes out of a group is not done yet");
    }
    Ok(())
}

fn without_layout(layer: &mut Shape) {
    OF_A_LAYOUT.iter().for_each(|name| layer.remove(key(name)));
    let own = has_any_layout(layer);
    for side in SIDES {
        if !own || layer.get(side).as_keyword().is_some_and(|sizing| sizing.name() == "fill") {
            layer.remove(side);
        }
    }
}

fn without_tokens_of_layout(layer: &mut Shape) {
    if let Value::Map(tokens) = layer.get(kw::APPLIED_TOKENS) {
        let mut tokens: Map = tokens.as_ref().clone();
        TOKENS_OF_A_LAYOUT.iter().for_each(|name| tokens.remove(&key(name).into()));
        layer.set(kw::APPLIED_TOKENS, Value::Map(tokens.into()));
    }
}

/// `remove-swap-slot`
pub fn without_slot(layer: &mut Shape) {
    let touched = layer.get(kw::TOUCHED);
    let groups = touched.items().unwrap_or_default().iter();
    let is_slot = |group: &Value| group.as_keyword().is_some_and(|group| group.name().starts_with("swap-slot-"));
    layer.set(kw::TOUCHED, Value::set(groups.filter(|group| !is_slot(group)).cloned().collect()));
}

fn board_of(board: &Shape) -> Option<Uuid> {
    if board.kind() == Some(kw::FRAME) {
        Some(board.id())
    } else {
        board.frame_id()
    }
}

impl<W: Watch> Session<'_, W> {
    /// The operation `move`, and the place of a new layer. The program asks for `naturalChildOrdering`, and the layers of a flex are kept from
    /// the last one.
    pub(crate) fn put_in(&mut self, id: Uuid, board: Uuid, place: Where) -> Result<()> {
        let parent = self.open.now().get(board).context("the board is not there")?;
        let count = parent.children().len();
        let is_grid = has_layout(parent, kw::GRID);
        let Where::Index(index) = place else {
            ensure!(is_grid, "the board has no grid");
            self.relocate(id, board, place)?;
            self.settle()?;
            return self.assign_cells(board);
        };
        ensure!(index.is_none_or(|index| index <= count), "index is after the last layer of the board");
        let index = if has_layout(parent, kw::FLEX) {
            index.map_or(0, |index| count - index)
        } else {
            index.unwrap_or(count)
        };
        self.relocate(id, board, Where::Index(Some(index)))?;
        self.settle()?;
        if is_grid { self.assign_cells(board) } else { Ok(()) }
    }

    pub(crate) fn move_to(&mut self, id: &str, to: Option<&str>, place: Where) -> Result<()> {
        let id = self.layer(id)?;
        let page = self.open.page;
        let own = self.open.now().get(id).and_then(|layer| layer.parent_id());
        let board = match to {
            None => own.context("the layer has no board")?,
            Some("page") => Uuid::ZERO,
            Some(to) => self.layer(to)?,
        };
        ensure!(self.open.page == page, "a layer cannot go to another page");
        self.put_in(id, board, place)
    }

    /// `relocate-shapes`
    pub(crate) fn relocate(&mut self, id: Uuid, parent: Uuid, place: Where) -> Result<()> {
        let objects = self.open.now().clone();
        check(&objects, id, parent)?;
        let trip = Trip::new(&objects, id, parent)?;
        let mut batch = self.batch();
        leave(batch.changes(), &objects, &trip)?;
        let board = objects.get(parent).context("the board is not there")?;
        if board.get(key("is-variant-container")).truthy() {
            self.join_variants(&mut batch, objects.get(id).context("the layer is not there")?, board)?;
        }
        arrive(batch.changes(), &objects, &trip, place)?;
        self.commit_batch(batch)?;
        let others = trip.old.into_iter().chain([id]).filter(|_| matches!(place, Where::Index(_)));
        self.lay_out_later(None, std::iter::once(parent).chain(others).collect());
        Ok(())
    }
}

/// `generate-relocate`, until the layer moves.
fn leave(changes: &mut Changes, objects: &Objects, trip: &Trip) -> Result<()> {
    let ids = [trip.id];
    let parent = objects.get(trip.parent).context("the board is not there")?;
    let mut each = |ids: &[Uuid], untouched: bool, change: &mut dyn FnMut(&mut Shape)| {
        changes.update(ids, untouched, |layer| {
            change(layer);
            Ok(())
        })
    };
    if !has_any_layout(parent) {
        each(&ids, false, &mut without_layout)?;
        each(&ids, false, &mut without_tokens_of_layout)?;
    }
    if trip.parent != Uuid::ZERO && parent.kind() == Some(kw::FRAME) {
        each(&ids, false, &mut |layer| {
            if layer.kind() == Some(kw::FRAME) {
                layer.set(key("hide-in-viewer"), true);
            }
        })?;
    }
    each(&trip.other_main, false, &mut without_slot)?;
    if trip.in_component {
        let all = tree::with_children_ids(objects, trip.id);
        each(&all, false, &mut |layer| layer.remove(kw::COMPONENT_ROOT))?;
    } else {
        each(&trip.heads, false, &mut |layer| layer.set(kw::COMPONENT_ROOT, true))?;
    }
    Ok(())
}

/// `generate-relocate`, from when the layer moves.
fn arrive(changes: &mut Changes, objects: &Objects, trip: &Trip, place: Where) -> Result<()> {
    let ids = [trip.id];
    let parent = objects.get(trip.parent).context("the board is not there")?;
    changes.redo(Action::Move {
        parent_id: trip.parent,
        shapes: ids.to_vec(),
        index: place.index(),
        ignore_touched: false,
        allow_altering_copies: false,
    });
    changes.apply()?;
    let mut each = |ids: &[Uuid], untouched: bool, change: &mut dyn FnMut(&mut Shape)| {
        changes.update(ids, untouched, |layer| {
            change(layer);
            Ok(())
        })
    };
    each(&trip.deroot, false, &mut |layer| layer.remove(kw::COMPONENT_ROOT))?;
    each(&trip.reroot, false, &mut |layer| layer.set(kw::COMPONENT_ROOT, true))?;
    let (across, down) = match trip.parent {
        Uuid::ZERO => (None, None),
        id if board_of(parent) == Some(id) => (Some("left"), Some("top")),
        _ => (Some("scale"), Some("scale")),
    };
    each(&ids, true, &mut |layer| {
        for (side, value) in [("constraints-h", across), ("constraints-v", down)] {
            match value {
                Some(value) => layer.set(key(side), key(value)),
                None => layer.remove(key(side)),
            }
        }
    })?;
    fix_sizes(changes, objects, trip)?;
    if has_layout(parent, kw::GRID) {
        arrive_in_grid(changes, objects, trip.id, trip.parent, place)?;
    }
    if parent.get(key("blocked")).truthy() {
        changes.update(&ids, false, |layer| {
            layer.set(key("blocked"), true);
            Ok(())
        })?;
    }
    let parents: Vec<Uuid> = std::iter::once(trip.parent).chain(trip.old).collect();
    let mut measured = changes.container().objects;
    let groups = resize_parents(&mut measured, &parents)?;
    changes.update(&groups, true, |group| {
        if let Some(measured) = measured.get(group.id()) {
            *group = measured.as_ref().clone();
        }
        Ok(())
    })?;
    Ok(())
}

/// The sizes that the layer cannot have in its new board, and the ones that the old board cannot have without it.
fn fix_sizes(changes: &mut Changes, objects: &Objects, trip: &Trip) -> Result<()> {
    let Some(old) = trip.old else { return Ok(()) };
    let fix = |layer: &mut Shape, sides: Vec<Keyword>| {
        sides.into_iter().for_each(|side| layer.set(side, key("fix")));
        Ok(())
    };
    let now = changes.container().objects;
    let board = now.get(trip.parent).context("the board is not there")?;
    changes.update(&[trip.id], false, |layer| {
        let sides = fixed_child(&now, board, layer);
        fix(layer, sides)
    })?;
    changes.update(&[old], false, |parent| {
        let sides = collapsed_by(objects, parent);
        fix(parent, sides)
    })?;
    Ok(())
}
