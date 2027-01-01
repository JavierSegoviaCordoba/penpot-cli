// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `update-rotation`, with `increase-rotation` and `set-delta-rotation-modifiers` of frontend/src/app/main/data/workspace: each layer turns around its own
//! center, with what it has inside. The layers are the ones of before the tokens.

use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::flex::follow;
use penpot_sync_engine::geom::{Modifiers, Tree, add_modifiers};
use penpot_sync_engine::refused::{Refused, Result};

use super::page::Page;

pub fn write(page: &mut Page, value: Option<f64>, ids: &[Uuid]) -> Result<()> {
    let Some(value) = value else { return Ok(()) };
    let mut tree = Tree::default();
    for id in ids {
        let Some(shape) = page.before.get(*id).filter(|shape| !shape.get(kw::BLOCKED).truthy()) else {
            continue;
        };
        let center = shape.selrect().ok_or_else(|| Refused::new("a layer that turns has no size"))?.center();
        let now = shape.get(kw::ROTATION).as_number().unwrap_or(0.0);
        // `rotation-modifiers` also moves the layer, by nothing when it turns around its own center.
        add_modifiers(&mut tree, *id, &Modifiers::default().with_turn(center, value - now)?);
    }
    let tree = follow(&page.before, tree)?;
    page.apply(&tree, |_, _| Ok(()))
}
