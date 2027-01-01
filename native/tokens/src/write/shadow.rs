// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `update-shadow`. Each time that Penpot writes a shadow it gives it another id, so the layers of a token always change.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::refused::Result;
use penpot_sync_engine::value::Value;

use super::edit::put;
use super::page::Page;
use crate::color::Color;

/// `random-uuid`, with the random keys that the standard library takes from the system.
fn random_id() -> Uuid {
    let half = || u128::from(RandomState::new().build_hasher().finish());
    let bits = (half() << 64) | half();
    Uuid::from_u128((bits & !(0xf << 76) & !(0x3 << 62)) | (0x4 << 76) | (0x2 << 62))
}

/// `value->shadow`
fn shadow(value: &Value) -> Value {
    let part = |name: &str| value.get(Keyword::new(name));
    let color = part("color")
        .as_text()
        .and_then(Color::read_valid)
        .map(|color| Value::map([(Keyword::new("color"), (&*color.to_hex()).into()), (kw::OPACITY, color.alpha.into())]));
    let style = if matches!(part("inset"), Value::Bool(true)) {
        "inner-shadow"
    } else {
        "drop-shadow"
    };
    let blur = part("blur");
    Value::map([
        (kw::ID, random_id().into()),
        (kw::HIDDEN, false.into()),
        (Keyword::new("offset-x"), part("offset-x")),
        (Keyword::new("offset-y"), part("offset-y")),
        (kw::BLUR, blur.as_number().map_or(blur, |blur| blur.max(0.0).into())),
        (Keyword::new("color"), color.unwrap_or_default()),
        (Keyword::new("spread"), part("spread")),
        (Keyword::new("style"), Keyword::new(style).into()),
    ])
}

pub fn write(page: &mut Page, value: &Value, ids: &[Uuid]) -> Result<()> {
    let Value::Vector(shadows) = value else { return Ok(()) };
    let shadows = Value::vector(shadows.iter().map(shadow).collect());
    page.edit_and_measure(ids, |shape| Ok(put(shape, kw::SHADOW, shadows.clone())))
}
