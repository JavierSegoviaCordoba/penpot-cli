// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The token that each attribute has to have.

use penpot_sync_engine::cljs::{Keyword, kw};
use penpot_sync_engine::value::{Map, Value};

use super::{Odd, Sides};
use crate::plain::{HEIGHT, WIDTH, blank, frame_side, key_order, sizing, token, tokens};

/// Given by the place where a layer is, and not by its component.
const OF_THE_PLACE: [Keyword; 8] = [
    kw::M1,
    kw::M2,
    kw::M3,
    kw::M4,
    kw::LAYOUT_ITEM_MIN_W,
    kw::LAYOUT_ITEM_MAX_W,
    kw::LAYOUT_ITEM_MIN_H,
    kw::LAYOUT_ITEM_MAX_H,
];
pub const CORNERS: [Keyword; 4] = [kw::R1, kw::R2, kw::R3, kw::R4];

pub struct Wanted<'s> {
    sides: &'s Sides<'s>,
    /// The attributes with another token than the one that they have to have, as {attribute [has want]}.
    odd: Map,
}

impl<'s> Wanted<'s> {
    pub fn new(sides: &'s Sides<'s>) -> Self {
        let mut wanted = Self { sides, odd: Map::default() };
        let mut all = Map::default();
        let place = sides.swapped.then_some(sides.place);
        for shape in [Some(sides.shape), Some(sides.main), place].into_iter().flatten() {
            for (attribute, _) in tokens(shape).map(|tokens| key_order(&tokens)).unwrap_or_default() {
                all.set(attribute, Value::Nil);
            }
        }
        for (attribute, _) in key_order(&all) {
            let has = token(sides.shape, attribute);
            if let Some(want) = wanted.want(attribute).filter(|want| *want != has) {
                wanted.odd.set(attribute, Value::vector(vec![has, want]));
            }
        }
        wanted
    }

    fn same_as_place(&self, attribute: Keyword) -> bool {
        self.sides.swapped && token(self.sides.shape, attribute) == token(self.sides.place, attribute)
    }

    /// A piece that was put there and has the size of the place is right, also when on its own it has another one: a link as tall as the button
    /// it replaces.
    pub fn is_sized_as_place(&self, axis: Keyword) -> bool {
        let apart = || (frame_side(Some(self.sides.shape), axis) - frame_side(Some(self.sides.place), axis)).abs();
        self.same_as_place(axis) && (token(self.sides.shape, axis).truthy() || apart() < 0.6)
    }

    /// The corners of a picture are of the frame where it is: right as its component has them, and as its place says.
    pub fn is_cornered_as_place(&self, corner: Keyword) -> bool {
        let same = || blank(&self.sides.shape.get(corner)) == blank(&self.sides.place.get(corner));
        self.same_as_place(corner) && (token(self.sides.shape, corner).truthy() || same())
    }

    /// `None`: it is of the layer, and any token is right.
    fn want(&self, attribute: Keyword) -> Option<Value> {
        let sides = self.sides;
        let is_side = attribute == WIDTH || attribute == HEIGHT;
        if is_side && self.is_sized_as_place(attribute) {
            return None;
        }
        let of_the_place = OF_THE_PLACE.contains(&attribute);
        let fills_height = || attribute == HEIGHT && sides.shape.get(kw::LAYOUT_ITEM_V_SIZING) == kw::FILL.into();
        if sides.root && (of_the_place || attribute == WIDTH || fills_height()) {
            return None;
        }
        let given = sides.swapped && sides.given.contains(&attribute);
        if given && !of_the_place && sizing(sides.shape, attribute) != kw::FIX.into() {
            return None;
        }
        let from_place = sides.swapped && (of_the_place || (CORNERS.contains(&attribute) && self.is_cornered_as_place(attribute)) || given);
        Some(token(if from_place { sides.place } else { sides.main }, attribute))
    }

    pub fn is_odd(&self, attribute: Keyword) -> bool {
        self.odd.find(&attribute.into()).is_some()
    }

    /// The same token: its value is looked at apart, as it can be another theme or another value.
    pub fn is_same(&self, attribute: Keyword) -> bool {
        let has = token(self.sides.shape, attribute);
        has.truthy() && self.want(attribute) == Some(has)
    }

    /// Whether the value is looked at with its token, and not here.
    pub fn is_by_token(&self, attribute: Keyword) -> bool {
        self.is_same(attribute) || self.is_odd(attribute)
    }

    pub fn odd_tokens(&self) -> Vec<Odd> {
        let all = key_order(&self.odd).into_iter();
        let one = |(attribute, both): (Keyword, Value)| {
            let [has, want] = both.items()? else { return None };
            Some(Odd {
                attribute: Keyword::new(&format!("token-{}", attribute.name())),
                has: has.clone(),
                want: want.clone(),
            })
        };
        all.filter_map(one).collect()
    }
}
