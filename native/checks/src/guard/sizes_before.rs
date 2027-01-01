// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The sizes that the layers of the libraries had. It is the only thing of a library as it was before that the checks ask for, and only when it
//! is not the one of now: so a library is never kept twice.

use penpot_sync_engine::cljs::Uuid;
use penpot_sync_engine::model::{Container, ContainerId, File, Files};
use penpot_sync_engine::value::Shape;
use rustc_hash::{FxHashMap, FxHashSet};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    pub fn of(shape: &Shape) -> Option<Self> {
        let rect = shape.selrect()?;
        Some(Self {
            width: rect.width,
            height: rect.height,
        })
    }

    /// Whether the other one is of another size.
    pub fn is_apart(&self, other: &Self) -> bool {
        let apart = |one: f64, other: f64| (one - other).abs() > f64::max(0.6, 0.02 * other);
        apart(self.width, other.width) || apart(self.height, other.height)
    }
}

/// The layers with their ids.
fn layers(container: &Container) -> Vec<(Uuid, Option<Size>)> {
    let layers = container.objects.to_map();
    layers
        .iter()
        .filter_map(|(id, _)| Some((id.as_uuid()?, Size::of(container.objects.get(id.as_uuid()?)?))))
        .collect()
}

/// A layer that is not here has the size that it had, or it was not there.
#[derive(Clone, Debug, Default)]
pub struct SizesBefore(FxHashMap<Uuid, Size>);

/// Reads the files as they were, one after another. Each one can be forgotten before the next one is read.
pub struct Reading {
    /// The size of each layer of now. Nil when the same id has several.
    now: FxHashMap<Uuid, Option<Size>>,
    seen: FxHashSet<Uuid>,
    found: SizesBefore,
}

impl Reading {
    pub fn new(now: &Files) -> Self {
        let mut sizes: FxHashMap<Uuid, Option<Size>> = FxHashMap::default();
        for (id, size) in now.values().flat_map(|file| file.containers()).flat_map(layers) {
            sizes
                .entry(id)
                .and_modify(|known| *known = known.filter(|known| Some(*known) == size))
                .or_insert(size);
        }
        Self {
            now: sizes,
            seen: FxHashSet::default(),
            found: SizesBefore::default(),
        }
    }

    /// The first file that has a layer is the one that says its size, as it was looked for before.
    pub fn add(&mut self, before: &File) {
        for container in before.containers().filter(|container| matches!(container.id, ContainerId::Page(_))) {
            for (id, size) in layers(container) {
                if !self.seen.insert(id) {
                    continue;
                }
                if let Some(size) = size
                    && self.now.get(&id).copied().flatten() != Some(size)
                {
                    self.found.0.insert(id, size);
                }
            }
        }
    }

    pub fn end(mut self) -> SizesBefore {
        self.found.0.shrink_to_fit();
        self.found
    }
}

impl SizesBefore {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether a layer of a component had another size.
    pub fn changed(&self, layer: Uuid, now: &Shape) -> bool {
        match (self.0.get(&layer), Size::of(now)) {
            (Some(before), Some(now)) => before.is_apart(&now),
            _ => false,
        }
    }
}
