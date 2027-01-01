// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The drawings of copies go back to the place that their frame gives them: `frame-drawings!` of `penpot-cli.laying-out`.

use anyhow::Result;
use penpot_checks::design::Design;
use penpot_checks::guard::in_order;
use penpot_checks::keep::scale::out_of_scale;
use penpot_sync_engine::cljs::Uuid;
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::value::Rect;

use crate::open::Open;

fn odd(objects: &Objects, design: &Design) -> Vec<(Uuid, Rect)> {
    let all = in_order(objects).into_iter();
    all.filter_map(|(id, layer)| Some((id, out_of_scale(objects, layer, |layer| design.near_main(objects, layer))?)))
        .collect()
}

impl Open<'_> {
    pub fn frame_drawings(&mut self) -> Result<()> {
        self.put_in_place(odd)
    }
}
