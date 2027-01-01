// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Whether some texts need another size: what `resize-wasm-text-modifiers` of Penpot works out, when nothing of it is a resize.

use anyhow::Result;
use penpot_renderer::page::Stage;
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::component::has_any_layout;
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::value::Shape;

/// `almost-zero?`
const SAME: f64 = 1e-4;

/// Whether the width and the height of a text follow what it says.
fn grows(objects: &Objects, layer: &Shape) -> [bool; 2] {
    let grow_type = layer.get(kw::GROW_TYPE).as_keyword().map(Keyword::name);
    let inside = layer
        .parent_id()
        .and_then(|parent| objects.get(parent))
        .is_some_and(|parent| has_any_layout(parent));
    let fills = |sizing: Keyword| inside && layer.get(sizing).as_keyword().map(Keyword::name) == Some("fill");
    [
        !matches!(grow_type, Some("fixed" | "auto-height")) && !fills(kw::LAYOUT_ITEM_H_SIZING),
        grow_type != Some("fixed") && !fills(kw::LAYOUT_ITEM_V_SIZING),
    ]
}

/// `translation?` of `apply-wasm-modifiers`.
pub fn same_sizes(stage: &mut Stage, objects: &Objects, ids: &[Uuid]) -> Result<bool> {
    let texts = ids
        .iter()
        .filter_map(|id| objects.get(*id))
        .filter(|layer| layer.kind() == Some(kw::TEXT));
    for layer in texts {
        let [width, height] = grows(objects, layer);
        let (Some([needs_width, needs_height]), Some(now)) = (stage.measure(layer.id())?, layer.selrect()) else {
            continue;
        };
        let other = |needs: f64, now: f64| (needs / now - 1.0).abs() >= SAME;
        if (width && other(needs_width, now.width)) || (height && other(needs_height, now.height)) {
            return Ok(false);
        }
    }
    Ok(true)
}
