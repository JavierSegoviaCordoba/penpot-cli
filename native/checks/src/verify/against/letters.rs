// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! How the letters of a text are, and what kind of layer it is.

use penpot_sync_engine::cljs::{Keyword, kw};
use penpot_sync_engine::refused::Result;
use penpot_sync_engine::text::{get_diff_attrs, get_diff_type};
use penpot_sync_engine::value::Value;

use super::wanted::Wanted;
use super::{Odd, Sides, compared};
use crate::plain::is_text;

const OF_COLOUR: [Keyword; 7] = [
    kw::FILLS,
    kw::FILL_COLOR,
    kw::FILL_OPACITY,
    kw::FILL_COLOR_GRADIENT,
    kw::FILL_IMAGE,
    kw::FILL_COLOR_REF_ID,
    kw::FILL_COLOR_REF_FILE,
];

/// The token that gives an attribute of the letters.
fn token_of(attribute: Keyword) -> Keyword {
    match attribute {
        kw::FONT_ID => kw::FONT_FAMILY,
        kw::FONT_VARIANT_ID | kw::FONT_STYLE => kw::FONT_WEIGHT,
        kw::TEXT_TRANSFORM => kw::TEXT_CASE,
        other => other,
    }
}

/// The ones that a token gives are looked at as a token: the colour with `fill`, all the others with `typography`, or each one with its own.
fn is_by_token(attribute: Keyword, wanted: &Wanted) -> bool {
    if OF_COLOUR.contains(&attribute) {
        wanted.is_same(kw::FILL)
    } else {
        wanted.is_same(kw::TYPOGRAPHY) || wanted.is_same(token_of(attribute))
    }
}

fn style(sides: &Sides, wanted: &Wanted) -> Result<Option<Odd>> {
    let (here, there) = (sides.shape.get(kw::CONTENT), sides.main.get(kw::CONTENT));
    if !get_diff_type(&here, &there)?.contains(&kw::TEXT_CONTENT_ATTRIBUTE) {
        return Ok(None);
    }
    let mut apart = get_diff_attrs(&here, &there)?;
    apart.retain(|attribute| ![kw::TEXT_CONTENT_TEXT, kw::TEXT_CONTENT_STRUCTURE].contains(attribute) && !is_by_token(*attribute, wanted));
    let mut names: Vec<_> = apart.into_iter().map(Keyword::name).collect();
    names.sort_unstable();
    Ok((!names.is_empty()).then(|| Odd {
        attribute: Keyword::new("text-style"),
        has: format!("another ({})", names.join(", ")).as_str().into(),
        want: "the one of its component".into(),
    }))
}

pub fn odd(sides: &Sides, wanted: &Wanted) -> Result<Vec<Odd>> {
    let mut found = Vec::new();
    if is_text(sides.shape) {
        found.extend(compared(
            Keyword::new("grow"),
            &sides.shape.get(kw::GROW_TYPE),
            &sides.main.get(kw::GROW_TYPE),
        ));
        if is_text(sides.main) {
            found.extend(style(sides, wanted)?);
        }
    }
    let (here, there): (Value, Value) = (sides.shape.get(kw::TYPE), sides.main.get(kw::TYPE));
    if here != there {
        found.push(Odd {
            attribute: kw::TYPE,
            has: here,
            want: there,
        });
    }
    Ok(found)
}
