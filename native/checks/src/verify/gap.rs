// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The gap comes from the first component up that has its own: the copies in between can have an old one (a fault of Penpot).

use penpot_sync_engine::cljs::kw;
use penpot_sync_engine::value::{Map, Shape, Value};

use super::seen::Seen;
use crate::design::Main;
use crate::plain::{has_token, swap_slot, token, tokens};

pub fn with_gap<'a>(seen: &Seen<'a>, shape: &Shape, main: Main<'a>) -> Main<'a> {
    if !shape.has(kw::LAYOUT) || swap_slot(shape).is_some() {
        return main;
    }
    let Some(source) = seen.look.design.gap_source(seen.objects, shape) else {
        return main;
    };
    let mut with = (*main.shape).clone();
    let mut applied = tokens(&with).map_or_else(Map::default, |applied| (*applied).clone());
    for side in [kw::ROW_GAP, kw::COLUMN_GAP] {
        applied.remove(&side.into());
    }
    for side in [kw::ROW_GAP, kw::COLUMN_GAP].into_iter().filter(|side| has_token(&source.shape, *side)) {
        applied.set(side, token(&source.shape, side));
    }
    with.set(kw::LAYOUT_GAP, source.shape.get(kw::LAYOUT_GAP));
    with.set(kw::APPLIED_TOKENS, Value::Map(applied.into()));
    Main {
        shape: with.into(),
        objects: main.objects,
    }
}
