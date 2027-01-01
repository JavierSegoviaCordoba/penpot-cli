// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What each layer inside of another one moves and grows when this one does: `app.common.geom.modifiers/set-objects-modifiers`.

use rustc_hash::FxHashMap;

use super::bounds::{Bounds, bounds_of, transform_bounds};
use super::{Modifiers, child_modifiers};
use crate::cljs::{Uuid, kw};
use crate::component::has_any_layout;
use crate::flex;
use crate::model::Objects;
use crate::model::tree::{is_kind, is_root, with_children_ids};
use crate::refused::Result;
use crate::value::Shape;

/// The modifiers of each layer that has them.
pub type Tree = FxHashMap<Uuid, Modifiers>;

/// `add-modifiers` of `app.common.geom.modif-tree`.
pub fn add_modifiers(tree: &mut Tree, id: Uuid, modifiers: &Modifiers) {
    if modifiers.is_empty() {
        return;
    }
    let both = tree.remove(&id).unwrap_or_default().with(modifiers);
    if !both.is_empty() {
        tree.insert(id, both);
    }
}

/// For a layer and everything inside, with nothing of what is outside.
pub fn follow_tree(objects: &Objects, id: Uuid, modifiers: Modifiers) -> Result<Tree> {
    let mut tree = Tree::from_iter([(id, modifiers)]);
    let ids = with_children_ids(objects, id);
    let mut inside = Objects::default();
    for shape in ids.iter().filter_map(|id| objects.get(*id)) {
        inside.set(shape.id(), shape.clone());
    }
    let mut pending = vec![id];
    while let Some(id) = pending.pop() {
        if let Some(shape) = inside.get(id) {
            pending.extend(shape.children().iter().rev());
            by_constraints(&inside, shape, &mut tree)?;
        }
    }
    if ids.iter().filter_map(|id| inside.get(*id)).any(|shape| has_any_layout(shape)) {
        flex::lay_out(&mut tree, &inside, id)?;
    }
    Ok(tree)
}

/// `set-modifiers-constraints`.
fn by_constraints(objects: &Objects, parent: &Shape, tree: &mut Tree) -> Result<()> {
    set_children_modifiers(tree, objects, parent, parent.children(), &|shape| bounds_of(shape))
}

/// `set-children-modifiers`, with the conditions of its callers: the children follow what their parent has in the tree.
/// The corners of a layer are given, because the ones of a layout are not the ones that the layer has.
pub fn set_children_modifiers(
    tree: &mut Tree,
    objects: &Objects,
    parent: &Shape,
    children: &[Uuid],
    bounds: &impl Fn(&Shape) -> Result<Bounds>,
) -> Result<()> {
    let holds_layers = [kw::FRAME, kw::GROUP, kw::BOOL].into_iter().any(|kind| is_kind(parent, kind))
        || (is_kind(parent, kw::SVG_RAW) && !parent.children().is_empty());
    let modifiers = tree.get(&parent.id()).filter(|modifiers| modifiers.reach_children()).cloned();
    let Some(modifiers) = modifiers.filter(|_| holds_layers && !is_root(parent)) else {
        return Ok(());
    };
    if modifiers.only_moves() {
        children.iter().for_each(|child| add_modifiers(tree, *child, &modifiers));
        return Ok(());
    }
    let now = bounds(parent)?;
    let (before, after) = (transform_bounds(&now, &modifiers.of_parent()), transform_bounds(&now, &modifiers));
    for child in children.iter().filter_map(|id| objects.get(*id)) {
        let follows = child_modifiers(parent, child, &modifiers, &bounds(child)?, &before, &after)?;
        add_modifiers(tree, child.id(), &follows);
    }
    Ok(())
}
