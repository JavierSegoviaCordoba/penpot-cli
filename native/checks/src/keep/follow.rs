// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The layers that do not follow their components, as their components say.

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::geom::move_content;
use penpot_sync_engine::refused::Result;
use penpot_sync_engine::value::{Map, Point, Shape, Value};
use rustc_hash::FxHashMap;

use super::with;
use crate::plain::{HEIGHT, WIDTH, tokens};
use crate::verify::Fault;

/// What a layer has to take.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wanted {
    /// {attribute value}; a nil goes away.
    own: Map,
    /// {attribute name}; a nil goes away.
    tokens: Map,
    /// {side length}. The size is for the page: what is inside goes with it.
    pub size: Map,
    /// How far its drawing is from its box.
    drawing: Option<Point>,
}

impl Wanted {
    fn take(&mut self, taken: &Map) {
        for (key, value) in taken.iter() {
            let Some(attribute) = key.as_keyword() else { continue };
            match (attribute, value.items()) {
                (WIDTH | HEIGHT, _) => {
                    self.size.set(attribute, value.clone());
                }
                (attribute, Some([x, y])) if attribute.name() == "drawing" => {
                    self.drawing = x.as_number().zip(y.as_number()).map(|(x, y)| Point::new(x, y));
                }
                _ => self.own.set(attribute, value.clone()),
            }
        }
    }

    /// The layer with its styles and tokens, but its size.
    pub fn mended(&self, shape: &Shape) -> Result<Shape> {
        let mut shape = shape.clone();
        with(&mut shape, &self.own);
        if let Some(off) = self.drawing {
            shape.set(kw::CONTENT, move_content(&shape.get(kw::CONTENT), Point::new(-off.x, -off.y))?);
        }
        if !self.tokens.is_empty() {
            let mut applied = tokens(&shape).map_or_else(Map::default, |applied| (*applied).clone());
            for (attribute, name) in self.tokens.iter() {
                if name.truthy() {
                    applied.insert(attribute.clone(), name.clone());
                } else {
                    applied.remove(attribute);
                }
            }
            shape.set(kw::APPLIED_TOKENS, Value::Map(applied.into()));
        }
        Ok(shape)
    }
}

/// What the layers with a fault that has one right answer have to take, in the order of the faults.
pub fn wanted(faults: &[Fault]) -> Vec<(Uuid, Wanted)> {
    let mut all: Vec<(Uuid, Wanted)> = Vec::new();
    let mut places: FxHashMap<Uuid, usize> = FxHashMap::default();
    for fault in faults {
        let Some(own) = &fault.own else { continue };
        let taken = own.take.as_ref().and_then(Value::as_map);
        let token = fault.attribute.name().strip_prefix("token-");
        if taken.is_none() && token.is_none() {
            continue;
        }
        let at = *places.entry(fault.layer).or_insert_with(|| {
            all.push((fault.layer, Wanted::default()));
            all.len() - 1
        });
        let wanted = &mut all[at].1;
        if let Some(taken) = taken {
            wanted.take(taken);
        }
        if let Some(token) = token {
            wanted.tokens.set(Keyword::new(token), own.want.clone().unwrap_or_default());
        }
    }
    all
}
