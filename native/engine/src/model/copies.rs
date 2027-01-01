// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Where the copies of each component are, so that the sync of one does not look at every layer of the file.

use rustc_hash::FxHashMap;

use super::{Container, ContainerId};
use crate::cljs::Uuid;
use crate::component::component_of;
use crate::value::Shape;

#[derive(Clone, Debug, Default)]
pub struct Copies(FxHashMap<(Uuid, ContainerId), Vec<Uuid>>);

impl Copies {
    pub fn of<'a>(containers: impl Iterator<Item = &'a Container>) -> Self {
        let mut found: FxHashMap<_, Vec<Uuid>> = FxHashMap::default();
        for container in containers {
            for id in container.objects.ids() {
                if let Some(component) = container.objects.get(id).and_then(|shape| component_of(shape)) {
                    found.entry((component, container.id)).or_default().push(id);
                }
            }
        }
        found.values_mut().for_each(Vec::shrink_to_fit);
        Self(found)
    }

    /// Nothing is taken away when a layer stops being a copy: who asks looks at the layer.
    pub fn add(&mut self, shape: &Shape, container: ContainerId) {
        let Some(component) = component_of(shape) else { return };
        let copies = self.0.entry((component, container)).or_default();
        if !copies.contains(&shape.id()) {
            copies.push(shape.id());
        }
    }

    pub fn get(&self, component: Uuid, container: ContainerId) -> &[Uuid] {
        self.0.get(&(component, container)).map(Vec::as_slice).unwrap_or_default()
    }
}
