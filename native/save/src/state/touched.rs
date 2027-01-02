// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `process-touched-change`: the component of a layer that changed is marked as changed now.

use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::component::{component_shape, is_main};
use penpot_sync_engine::model::ContainerId;
use penpot_sync_engine::value::Value;
use rustc_hash::FxHashSet;

use super::State;

#[derive(Default)]
pub(super) struct Touched(FxHashSet<(ContainerId, Uuid)>);

impl Touched {
    pub fn add(&mut self, container: ContainerId, layer: Uuid) {
        self.0.insert((container, layer));
    }
}

impl State {
    pub(super) fn mark(&mut self, touched: Touched, now: i64) {
        let of_one = |(container, layer): &(ContainerId, Uuid)| match *container {
            ContainerId::Component(id) => Some(id),
            ContainerId::Page(page) => {
                let layers = &self.page(page)?.layers;
                let top = component_shape(layers, layers.get(*layer)?, true).filter(|top| is_main(top))?;
                top.get(kw::COMPONENT_ID).as_uuid()
            }
        };
        let components: FxHashSet<Uuid> = touched.0.iter().filter_map(of_one).collect();
        for id in components {
            self.set_entry(kw::COMPONENTS, id, |component| component.set(kw::MODIFIED_AT, Value::Date(now)));
        }
    }
}
