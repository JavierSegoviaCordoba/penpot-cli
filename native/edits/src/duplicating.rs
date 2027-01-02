// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A layer again, over itself, with everything that it has inside: the operation `duplicate`, with `generate-duplicate-changes` of Penpot.

use std::sync::Arc;

use anyhow::{Context, Result, bail, ensure};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw, next_id};
use penpot_sync_engine::component::{component_of, file_of, has_layout, in_copy, is_head, is_main, is_root_of_component};
use penpot_sync_engine::geom::move_shape;
use penpot_sync_engine::model::tree::{with_children_ids, with_parents};
use penpot_sync_engine::model::{Action, Objects};
use penpot_sync_engine::sync::{new_copy_at, remap_cells};
use penpot_sync_engine::value::{Point, Shape, Value};
use rustc_hash::FxHashMap;

use crate::properties::key;
use crate::relocating::without_slot;
use crate::session::Session;
use crate::watch::Watch;

/// `detach-shape`
const OF_A_COPY: [Keyword; 6] = [
    kw::COMPONENT_ID,
    kw::COMPONENT_FILE,
    kw::COMPONENT_ROOT,
    kw::MAIN_INSTANCE,
    kw::SHAPE_REF,
    kw::TOUCHED,
];

struct New {
    layer: Shape,
    /// Whether the components where it goes do not take it as something that somebody chose.
    is_quiet: bool,
}

/// Where a layer goes, and what is known of it.
#[derive(Clone, Copy)]
struct Inside {
    parent: Uuid,
    frame: Uuid,
    /// Whether the new parent is of a component.
    in_component: bool,
    parent_in_copy: bool,
    /// Whether some layer that is copied around this one is the head of a component.
    of_component: bool,
    is_child: bool,
    without_slots: bool,
}

struct Copier<'a, W> {
    session: &'a Session<'a, W>,
    objects: &'a Objects,
    layers: Vec<New>,
    /// The id of each layer, and the one of its copy.
    ids: FxHashMap<Uuid, Uuid>,
}

fn check(objects: &Objects, id: Uuid) -> Result<()> {
    let layer = objects.get(id).context("the layer is not there")?;
    let parent = layer
        .parent_id()
        .and_then(|parent| objects.get(parent))
        .context("the layer has no board")?;
    // `allow-duplicate?`
    ensure!(
        !(in_copy(layer) && !is_head(layer)) && !(is_head(layer) && in_copy(parent)),
        "the layers of a copy are the ones of its component"
    );
    if has_layout(parent, kw::GRID) {
        bail!("a layer of a grid is not duplicated yet: move the copy of it to its cell");
    }
    let of_variants = |layer: &Shape| layer.get(key("variant-id")).truthy() || layer.get(key("is-variant-container")).truthy();
    let all = with_children_ids(objects, id);
    if of_variants(parent) || all.iter().filter_map(|id| objects.get(*id)).any(|layer| of_variants(layer)) {
        bail!("a variant, or the board of some of them, is not duplicated yet: use add-variant");
    }
    Ok(())
}

impl<W: Watch> Copier<'_, W> {
    /// `generate-duplicate-shape-change`
    fn copy(&mut self, old: &Arc<Shape>, place: Inside) -> Result<()> {
        if is_main(old) {
            return self.copy_of_main(old, place);
        }
        let id = next_id();
        self.ids.insert(old.id(), id);
        let of_component = place.of_component || is_head(old);
        let into_component = of_component && place.in_component;
        let nested = is_head(old) && !is_root_of_component(old);
        let mut layer = old.as_ref().clone();
        layer.set(kw::ID, id);
        layer.set(kw::PARENT_ID, place.parent);
        layer.set(kw::FRAME_ID, place.frame);
        if nested && place.without_slots && !place.parent_in_copy {
            without_slot(&mut layer);
        }
        for name in [kw::SHAPES, key("use-for-thumbnail")] {
            layer.remove(name);
        }
        if !is_root_of_component(old) {
            layer.remove(kw::MAIN_INSTANCE);
        }
        if into_component {
            layer.remove(kw::COMPONENT_ROOT);
        } else if is_head(old) {
            layer.set(kw::COMPONENT_ROOT, true);
        }
        let is_board = old.kind() == Some(kw::FRAME);
        if is_board || [kw::GROUP, kw::BOOL].iter().any(|kind| old.kind() == Some(*kind)) {
            layer.set(kw::SHAPES, Value::vector(Vec::new()));
        }
        move_shape(&mut layer, Point::new(0.0, 0.0))?;
        if !of_component {
            OF_A_COPY.iter().for_each(|name| layer.remove(*name));
        }
        let inside = Inside {
            parent: id,
            frame: if is_board { id } else { place.frame },
            in_component: place.in_component || in_copy(&layer) || is_head(&layer),
            parent_in_copy: in_copy(&layer),
            of_component,
            is_child: true,
            without_slots: place.without_slots && !is_head(old),
        };
        self.layers.push(New {
            layer,
            is_quiet: of_component && place.is_child,
        });
        for child in old.children() {
            let child = self.objects.get(*child).context("a layer has a child that is not in the page")?;
            self.copy(child, inside)?;
        }
        Ok(())
    }

    /// `generate-duplicate-component-change`: a main is not made again, a copy of its component goes there.
    fn copy_of_main(&mut self, main: &Arc<Shape>, place: Inside) -> Result<()> {
        ensure!(!place.in_component, "a component cannot have another one inside");
        let (file, component) = file_of(main).zip(component_of(main)).context("the main has no component")?;
        let library = self
            .session
            .open
            .files
            .get(&file)
            .context("the component is of a library that is not there")?;
        if library.component(component, false).is_none() {
            bail!("the main of a component that was deleted is not duplicated yet");
        }
        ensure!(
            main.kind() == Some(kw::FRAME),
            "the main of a component that is not a board is not duplicated yet"
        );
        let number = |name| main.get(name).as_number().context("the main has no place");
        let at = Point::new(number(kw::X)?, number(kw::Y)?);
        let id = next_id();
        self.ids.insert(main.id(), id);
        for (number, layer) in new_copy_at(library, component, id, at)?.into_iter().enumerate() {
            let mut layer = Arc::unwrap_or_clone(layer);
            if number == 0 {
                layer.set(kw::PARENT_ID, place.parent);
                layer.set(kw::FRAME_ID, place.frame);
            }
            self.layers.push(New { layer, is_quiet: true });
        }
        Ok(())
    }

    /// What says the id of another layer that is copied too: `remap-interactions` and `remap-grid-cells`.
    fn follow(&self, old: &Shape, layer: &mut Shape) -> Result<()> {
        if has_layout(old, kw::GRID) {
            let ids: Vec<(Uuid, Uuid)> = self.ids.iter().map(|(old, new)| (*old, *new)).collect();
            layer.set(kw::LAYOUT_GRID_CELLS, remap_cells(&old.get(kw::LAYOUT_GRID_CELLS), &ids));
        }
        let interactions = old.get(key("interactions"));
        if interactions.is_nil() {
            return Ok(());
        }
        let destination = key("destination");
        let mut kept = Vec::new();
        for interaction in interactions.items().unwrap_or_default() {
            let Some(goal) = interaction.get(destination).as_uuid() else {
                kept.push(interaction.clone());
                continue;
            };
            if let Some(new) = self.ids.get(&goal) {
                kept.push(crate::properties::with(interaction, &[(destination, (*new).into())]));
            } else if with_parents(self.objects, goal).any(|layer| is_main(layer) && self.ids.contains_key(&layer.id())) {
                bail!("a link to a layer inside of a component is not duplicated yet");
            } else if self.objects.get(goal).is_some() {
                kept.push(interaction.clone());
            }
        }
        layer.set(key("interactions"), Value::vector(kept));
        Ok(())
    }
}

impl<W: Watch> Session<'_, W> {
    pub(crate) fn duplicate_layer(&mut self, id: &str, as_name: Option<&str>) -> Result<()> {
        let id = self.layer(id)?;
        let new = self.copy_over(id)?;
        if let Some(as_name) = as_name {
            self.names.insert(as_name.to_owned(), new);
        }
        Ok(())
    }

    /// `duplicate-shapes`
    fn copy_over(&mut self, id: Uuid) -> Result<Uuid> {
        let objects = self.open.now().clone();
        check(&objects, id)?;
        let layer = objects.get(id).context("the layer is not there")?;
        let (parent, frame) = layer.parent_id().zip(layer.frame_id()).context("the layer has no board")?;
        let above = objects.get(parent).context("the layer has no board")?;
        let guided = self.in_page(self.open.pages[self.open.page].id).get(key("guides"));
        let mut guides = guided.as_map().into_iter().flat_map(|all| all.iter());
        if guides.any(|(_, guide)| guide.get(kw::FRAME_ID).as_uuid() == Some(id)) {
            bail!("a board that has guides is not duplicated yet");
        }
        let index = above
            .children()
            .iter()
            .position(|child| *child == id)
            .context("the layer is not in its board")?;
        let in_component = in_copy(above) || is_head(above) || with_parents(&objects, parent).any(|layer| is_main(layer));
        let place = Inside {
            parent,
            frame,
            in_component,
            parent_in_copy: in_copy(above),
            of_component: false,
            is_child: false,
            without_slots: true,
        };
        let (layers, ids) = {
            let mut copier = Copier {
                session: self,
                objects: &objects,
                layers: Vec::new(),
                ids: FxHashMap::default(),
            };
            copier.copy(layer, place)?;
            let back: FxHashMap<Uuid, Uuid> = copier.ids.iter().map(|(old, new)| (*new, *old)).collect();
            let mut layers = std::mem::take(&mut copier.layers);
            for new in &mut layers {
                let old = back.get(&new.layer.id()).and_then(|old| objects.get(*old));
                if let Some(old) = old.filter(|old| !is_main(old)) {
                    copier.follow(old, &mut new.layer)?;
                }
            }
            (layers, copier.ids)
        };
        let new = ids[&id];
        let mut batch = self.batch();
        for (number, layer) in layers.into_iter().enumerate() {
            batch.add(Action::Add {
                id: layer.layer.id(),
                parent_id: layer.layer.parent_id(),
                frame_id: layer.layer.frame_id(),
                index: (number == 0).then_some(index + 1),
                ignore_touched: layer.is_quiet,
                shape: layer.layer.into(),
            })?;
        }
        self.commit_batch(batch)?;
        if layer.kind() == Some(kw::FRAME) && self.starts_flow(id) {
            self.add_flow(next_id(), &self.next_flow(), new)?;
        }
        self.lay_out_later(None, vec![frame]);
        Ok(new)
    }
}
