// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! An update throws away what a person had put in a layer when its component has another one in its place: where it has to go.

use std::sync::Arc;

use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::component::{component_of, is_head, touched_group};
use penpot_sync_engine::model::{Objects, tree};
use penpot_sync_engine::value::Shape;
use rustc_hash::FxHashSet;

use crate::guard::in_order;
use crate::plain::{base_name, is_text, swap_slot};

/// What a person chose in a copy: its words, which component goes in that place, or only if it is seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    Component,
    Words,
    Hidden,
}

impl Held {
    fn of(shape: &Shape) -> Option<Self> {
        let words = touched_group(shape, kw::TEXT_CONTENT_TEXT) || touched_group(shape, kw::TEXT_CONTENT_STRUCTURE);
        if is_text(shape) && words {
            Some(Self::Words)
        } else if component_of(shape).is_some() && swap_slot(shape).is_some() {
            Some(Self::Component)
        } else {
            touched_group(shape, kw::VISIBILITY_GROUP).then_some(Self::Hidden)
        }
    }

    fn fits(self, shape: &Shape, old: &Shape) -> bool {
        match self {
            Self::Words => is_text(shape),
            Self::Component => is_head(shape),
            Self::Hidden => shape.kind() == old.kind(),
        }
    }
}

/// The layers that have their place, and the new ones that have taken it.
#[derive(Debug, Default)]
pub struct Carried {
    done: FxHashSet<Uuid>,
    claimed: FxHashSet<Uuid>,
}

impl Carried {
    /// The ones that had their place: [old layer, new layer]. The layers go in the order of the page as it was. First the components of every page, twice,
    /// as one can have another one inside; then the words, then what is only seen or hidden.
    pub fn next(&mut self, old: &Objects, new: &Objects, kind: Held) -> Vec<(Uuid, Uuid)> {
        let mut pairs = Vec::new();
        for (id, shape) in in_order(old) {
            if new.contains(id) || self.done.contains(&id) || Held::of(shape) != Some(kind) {
                continue;
            }
            if let Some(place) = place_for(old, new, shape, kind, &self.claimed) {
                self.claimed.insert(place);
                pairs.push((id, place));
            }
        }
        self.done.extend(pairs.iter().map(|(id, _)| *id));
        pairs
    }

    /// The layers that went away and are in another place: nobody has to ask for them.
    pub fn done(&self) -> impl Iterator<Item = Uuid> + '_ {
        self.done.iter().copied()
    }
}

/// The names of what is around a layer, until `near`.
fn names(objects: &Objects, id: Uuid, near: Uuid) -> Vec<String> {
    let around = tree::parent_ids(objects, id).into_iter().take_while(|parent| *parent != near);
    around
        .map(|parent| objects.get(parent).map(|parent| base_name(parent)).unwrap_or_default())
        .collect()
}

/// The new layer that has taken the place of one that is not there any more: of the same kind and name, inside of the nearest parent that is still there.
/// With several, the one with more parents of the same names. Nil when it is not clear: nobody guesses.
fn place_for(old: &Objects, new: &Objects, shape: &Arc<Shape>, kind: Held, claimed: &FxHashSet<Uuid>) -> Option<Uuid> {
    let near = tree::parent_ids(old, shape.id()).into_iter().find(|parent| new.contains(*parent))?;
    if near == Uuid::ZERO {
        return None;
    }
    let (mine, name) = (names(old, shape.id(), near), base_name(shape));
    let fits = |id: &Uuid| {
        let is = |found: &Arc<Shape>| base_name(found) == name && kind.fits(found, shape);
        !old.contains(*id) && !claimed.contains(id) && new.get(*id).is_some_and(is)
    };
    let same = |id: Uuid| names(new, id, near).iter().zip(&mine).take_while(|(one, other)| one == other).count();
    let all: Vec<_> = tree::children_ids(new, near).into_iter().filter(fits).map(|id| (same(id), id)).collect();
    let most = all.iter().map(|(same, _)| *same).max()?;
    let mut best = all.into_iter().filter(|(same, _)| *same == most);
    let (_, id) = best.next()?;
    best.next().is_none().then_some(id)
}
