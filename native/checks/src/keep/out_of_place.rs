// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The swapped pieces that an update left without what the layer of their place says, when nothing marks it as theirs. The update takes such a piece
//! as a copy on its own: that it is hidden, that it fills its place, its size and its name come then from the component of the piece.

use std::sync::Arc;

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::component::component_of;
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::value::{Map, Shape, Value};

use super::with;
use crate::design::Design;
use crate::guard::in_order;
use crate::plain::{HEIGHT, WIDTH, frame_side, sizing, swap_slot, token, tokens};

/// What a layer has for the place where it is, and not for what it is.
const TOKENS_OF_A_PLACE: [Keyword; 8] = [
    kw::M1,
    kw::M2,
    kw::M3,
    kw::M4,
    kw::LAYOUT_ITEM_MIN_W,
    kw::LAYOUT_ITEM_MAX_W,
    kw::LAYOUT_ITEM_MIN_H,
    kw::LAYOUT_ITEM_MAX_H,
];

/// What a piece has to have.
#[derive(Clone, Debug)]
pub struct OutOfPlace {
    pub page: Uuid,
    pub layer: Uuid,
    /// {attribute value}; a nil goes away.
    pub own: Map,
    /// {side length}. The size is for the page: what is inside goes with it.
    pub size: Map,
    pub tokens: Map,
}

struct Lost {
    own: Vec<Keyword>,
    size: Vec<Keyword>,
    tokens: Vec<Keyword>,
}

impl Lost {
    fn between(before: &Shape, now: &Shape) -> Self {
        let keep = |all: &[Keyword], is: &dyn Fn(Keyword) -> bool| all.iter().copied().filter(|one| is(*one)).collect();
        let own = [kw::NAME, kw::HIDDEN, kw::LAYOUT_ITEM_H_SIZING, kw::LAYOUT_ITEM_V_SIZING];
        Self {
            own: keep(&own, &|attribute| before.get(attribute) != now.get(attribute)),
            size: keep(&[WIDTH, HEIGHT], &|axis| {
                (frame_side(Some(before), axis) - frame_side(Some(now), axis)).abs() > 0.01
            }),
            tokens: keep(&TOKENS_OF_A_PLACE, &|attribute| {
                token(before, attribute).truthy() && !token(now, attribute).truthy()
            }),
        }
    }

    fn is_empty(&self) -> bool {
        self.own.is_empty() && self.size.is_empty() && self.tokens.is_empty()
    }
}

/// `before`: the file before the update.
pub fn out_of_place(before: &Design, now: &Design) -> Vec<OutOfPlace> {
    let pages = now.pages().into_iter();
    pages
        .filter_map(|page| Some((page.id, before.page(before.id(), page.id)?, page.objects)))
        .flat_map(|(page, old, new)| of_page(page, old, new, now))
        .collect()
}

fn of_page(page: Uuid, old: &Objects, new: &Objects, design: &Design) -> Vec<OutOfPlace> {
    let pieces = in_order(new).into_iter().filter(|(_, shape)| swap_slot(shape).is_some());
    let one = |(layer, shape): (Uuid, &Arc<Shape>)| {
        let was = old.get(layer).filter(|was| component_of(was) == component_of(shape))?;
        let lost = Some(Lost::between(was, shape)).filter(|lost| !lost.is_empty())?;
        let main = design.near_main(new, shape).map(|main| main.shape);
        let from = main.as_ref().unwrap_or(was);
        let entry = |key: Keyword, value: Value| (Value::from(key), value);
        let of_token = |attribute: Keyword| {
            let given = token(from, attribute);
            entry(attribute, if given.truthy() { given } else { token(was, attribute) })
        };
        let of_own = |attribute: Keyword| entry(attribute, if attribute == kw::NAME { was } else { from }.get(attribute));
        let sized = lost.size.into_iter().filter(|axis| sizing(from, *axis) == kw::FIX.into());
        Some(OutOfPlace {
            page,
            layer,
            own: lost.own.into_iter().map(of_own).collect(),
            size: sized.map(|axis| entry(axis, frame_side(Some(from), axis).into())).collect(),
            tokens: lost.tokens.into_iter().map(of_token).collect(),
        })
    };
    pieces.filter_map(one).collect()
}

/// `with-place-tokens`: with the ones of its place that it does not have.
fn with_tokens(shape: &mut Shape, given: &Map) {
    let mut applied = tokens(shape).map_or_else(Map::default, |applied| (*applied).clone());
    let lost: Vec<_> = TOKENS_OF_A_PLACE
        .into_iter()
        .filter(|key| given.get(*key).truthy() && !token(shape, *key).truthy())
        .collect();
    if lost.is_empty() {
        return;
    }
    for key in lost {
        applied.set(key, given.get(key).clone());
    }
    shape.set(kw::APPLIED_TOKENS, Value::Map(applied.into()));
}

impl OutOfPlace {
    /// The piece as its place says, but its size.
    pub fn mended(&self, shape: &Shape) -> Shape {
        let mut shape = shape.clone();
        with(&mut shape, &self.own);
        with_tokens(&mut shape, &self.tokens);
        shape
    }
}
