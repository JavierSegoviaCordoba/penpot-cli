// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `update-shape-radius-for-corners`, and `set-radius-for-corners` of common/src/app/common/types/shape/radius.cljc.

use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::refused::Result;

use super::action::Action;
use super::edit::put;
use super::page::Page;
use crate::order::Attributes;

const CORNERS: [penpot_sync_engine::cljs::Keyword; 4] = [kw::R1, kw::R2, kw::R3, kw::R4];
/// Where each corner goes when the layer is turned over.
const FLIP_X: [usize; 4] = [1, 0, 3, 2];
const FLIP_Y: [usize; 4] = [3, 2, 1, 0];

pub fn write(page: &mut Page, value: Option<f64>, ids: &[Uuid], attributes: &Attributes) -> Result<()> {
    let Some(value) = value else { return Ok(()) };
    let value = value.max(0.0);
    let corners = attributes.split(&Action::Radius.attributes()).0.walk();
    page.edit_and_measure(ids, |shape| {
        if !matches!(shape.kind(), Some(kind) if kind == kw::FRAME || kind.name() == "rect") {
            return Ok(false);
        }
        let (flip_x, flip_y) = (shape.get(kw::FLIP_X).truthy(), shape.get(kw::FLIP_Y).truthy());
        let mut changed = false;
        for corner in corners.iter().filter_map(|corner| CORNERS.iter().position(|known| known == corner)) {
            let corner = if flip_x { FLIP_X[corner] } else { corner };
            let corner = if flip_y { FLIP_Y[corner] } else { corner };
            changed |= put(shape, CORNERS[corner], value.into());
        }
        Ok(changed)
    })
}
