// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `update-fill`: `assoc-shape-fill` of frontend/src/app/main/data/workspace/colors.cljs for a layer, and `update-text-with-function` of texts.cljs
//! for a text, whose fills are in its parts.

use std::sync::Arc;

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::refused::{Refused, Result};
use penpot_sync_engine::text::transform_nodes;
use penpot_sync_engine::value::{Fills, Map, Value};

use super::edit::{from_map, put};
use super::page::Page;
use super::text::has_style;
use crate::color::Color;

/// The attributes of a part of a text from before there were lists of fills.
const OLD: [&str; 6] = [
    "fill-color",
    "fill-opacity",
    "fill-color-gradient",
    "fill-color-ref-file",
    "fill-color-ref-id",
    "fill-image",
];

/// The first fill is another one, without anything of the old one, and the rest stay.
fn with_first(fills: &Value, fill: &Value) -> Result<Value> {
    let one = || Fills::from_plain(&Value::vector(vec![fill.clone()])).map_err(Refused::new);
    Ok(match fills {
        Value::Nil => Value::Fills(Arc::new(one()?)),
        Value::Fills(fills) => {
            let mut new = one()?;
            new.0.extend(fills.0.iter().skip(1).cloned());
            Value::Fills(Arc::new(new))
        }
        Value::Vector(fills) => Value::vector(std::iter::once(fill).chain(fills.iter().skip(1)).cloned().collect()),
        _ => return Err(Refused::new("the fills of a layer are not a vector")),
    })
}

/// `migrate-node`: the old colour goes after the fills. The image of a fill is also left where it was.
fn migrate(part: &mut Map) -> Result<()> {
    let old: Map = OLD
        .iter()
        .map(|key| Value::from(Keyword::new(key)))
        .filter_map(|key| part.find(&key).cloned().map(|value| (key, value)))
        .collect();
    if old.is_empty() {
        return Ok(());
    }
    for (key, _) in old.iter().filter(|(key, _)| *key != Keyword::new("fill-image").into()) {
        part.remove(key);
    }
    let fills = match part.get(kw::FILLS) {
        Value::Nil => Value::vector(vec![from_map(old)]),
        Value::Vector(fills) => Value::vector(fills.iter().cloned().chain([from_map(old)]).collect()),
        _ => return Err(Refused::new("a text has an old colour and fills that are not a vector")),
    };
    part.set(kw::FILLS, fills);
    Ok(())
}

fn of_part(part: &Value, fill: &Value) -> Result<Option<Value>> {
    let Some(map) = part.as_map().filter(|_| has_style(part)) else {
        return Ok(None);
    };
    let mut map = map.clone();
    migrate(&mut map)?;
    let fills = match map.get(kw::FILLS) {
        Value::Nil => Value::vector(vec![fill.clone()]),
        now => with_first(now, fill)?,
    };
    map.set(kw::FILLS, fills);
    let new = from_map(map);
    Ok((new != *part).then_some(new))
}

pub fn fill(page: &mut Page, color: Color, ids: &[Uuid]) -> Result<()> {
    let fill = Value::map([(kw::FILL_COLOR, (&*color.to_hex()).into()), (kw::FILL_OPACITY, color.alpha.into())]);
    page.edit(ids, |shape| {
        if shape.kind() != Some(kw::TEXT) {
            let fills = with_first(&shape.get(kw::FILLS), &fill)?;
            return Ok(put(shape, kw::FILLS, fills));
        }
        let changed = put(shape, kw::FILLS, Value::Nil);
        let content = transform_nodes(&shape.get(kw::CONTENT), &|part| of_part(part, &fill))?;
        Ok(put(shape, kw::CONTENT, content) || changed)
    })
}
