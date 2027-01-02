// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The attributes of the parts of a text: `update-typography` and the functions that it calls.

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::refused::Result;
use penpot_sync_engine::text::transform_nodes;
use penpot_sync_engine::value::{Map, Value};

use super::active::Active;
use super::edit::{from_map, map_of, put};
use super::page::Page;
use crate::fonts::Fonts;
use crate::js::number::to_text;
use crate::parse::weight;

/// The order of `update-typography`.
pub const PARTS: [&str; 7] = [
    "font-size",
    "font-family",
    "font-weight",
    "letter-spacing",
    "text-case",
    "text-decoration",
    "line-height",
];

enum Change {
    Set(Keyword, Value),
    /// The id and the name of a font, or the name that no font has.
    Family(Option<(String, String)>, Value),
    Weight(weight::Weight),
}

/// Whether a part of a text has a style of its own: a piece of text or a paragraph.
pub fn has_style(part: &Value) -> bool {
    match part.get(kw::TYPE) {
        Value::Nil => part.get(kw::TEXT).as_text().is_some(),
        kind => kind.as_text() == Some("paragraph"),
    }
}

fn family(fonts: &Fonts, value: &Value) -> Change {
    let name = value.items().and_then(<[Value]>::first).cloned().unwrap_or_default();
    let Some(text) = name.as_text() else {
        return Change::Family(None, Value::Nil);
    };
    // Penpot means the quotes. It gives a regular expression where the signs go, so the signs that write it are taken off too.
    let text = text.trim_matches(|sign| matches!(sign, '"' | '\'' | '[' | ']' | '/'));
    let font = fonts.of_family(text).map(|font| (font.id.clone(), font.family.clone()));
    Change::Family(font, text.into())
}

/// `None` when Penpot writes nothing with this value.
fn change(fonts: &Fonts, attribute: &str, value: &Value) -> Result<Option<Change>> {
    let set = |key: &str, value: Value| Some(Change::Set(Keyword::new(key), value));
    let number = value.as_number();
    Ok(match attribute {
        "font-size" | "letter-spacing" => number.and_then(|n| set(attribute, (&*to_text(n)).into())),
        "line-height" => number.and_then(|n| set(attribute, n.into())),
        "text-case" => value.as_text().and_then(|case| set("text-transform", case.into())),
        "text-decoration" => match value.as_text() {
            Some("strike-through") => set(attribute, "line-through".into()),
            Some(line @ ("none" | "underline")) => set(attribute, line.into()),
            _ => None,
        },
        "font-weight" => match value {
            Value::Text(text) => weight::read(text),
            Value::Number(n) => weight::read(&to_text(*n)),
            _ => None,
        }
        .map(Change::Weight),
        _ => Some(family(fonts, value)),
    })
}

impl Change {
    /// Nil takes a key away, as `txt-merge` does.
    fn apply(&self, part: &mut Map, fonts: &Fonts, has_weight: bool) {
        let mut set = |key: Keyword, value: Value| {
            if value.is_nil() {
                part.remove(&key.into());
            } else {
                part.set(key, value);
            }
        };
        let (style, plain_weight, variant) = (Keyword::new("style"), Keyword::new("weight"), Keyword::new("font-variant-id"));
        match self {
            Self::Set(key, value) => set(*key, value.clone()),
            Self::Weight(weight) => {
                // Penpot leaves here the weight twice, once with a name that nobody reads but the change of a family.
                let italic: Value = weight.italic.then_some("italic").into();
                set(plain_weight, weight.weight.into());
                if weight.italic {
                    set(style, italic.clone());
                }
                set(kw::FONT_WEIGHT, weight.weight.into());
                set(kw::FONT_STYLE, italic.clone());
                let font = part.get(Keyword::new("font-id")).clone();
                if let Some(closest) = fonts.closest(&font, &weight.weight.into(), &italic) {
                    part.set(variant, closest);
                }
            }
            Self::Family(font, name) => {
                let id = match font {
                    Some((id, _)) => id.as_str().into(),
                    None => part.get(Keyword::new("font-id")).clone(),
                };
                let closest = has_weight.then(|| fonts.closest(&id, part.get(plain_weight), part.get(style))).flatten();
                let closest = closest.map(Value::from);
                let (id, name): (Value, Value) = match font {
                    Some((id, name)) => (id.as_str().into(), name.as_str().into()),
                    None => ("00000000-0000-0000-0000-000000000000".into(), name.clone()),
                };
                part.set(Keyword::new("font-id"), id);
                if name.is_nil() {
                    part.remove(&kw::FONT_FAMILY.into());
                } else {
                    part.set(kw::FONT_FAMILY, name);
                }
                if let Some(closest) = closest {
                    part.set(variant, closest);
                }
            }
        }
    }

    fn changes_the_size(&self) -> bool {
        !matches!(self, Self::Set(key, _) if matches!(key.name(), "text-transform" | "text-decoration"))
    }
}

fn write(page: &mut Page, fonts: &Fonts, changes: &[Change], ids: &[Uuid]) -> Result<()> {
    page.edit(ids, |shape| {
        let has_weight = shape.get(kw::APPLIED_TOKENS).get(kw::FONT_WEIGHT).truthy();
        let content = transform_nodes(&shape.get(kw::CONTENT), &|part| {
            if !has_style(part) {
                return Ok(None);
            }
            let mut map = map_of(part);
            for change in changes {
                change.apply(&mut map, fonts, has_weight);
                map.remove(&Keyword::new("typography-ref-file").into());
                map.remove(&Keyword::new("typography-ref-id").into());
            }
            let new = from_map(map);
            Ok((new != *part).then_some(new))
        })?;
        Ok(put(shape, kw::CONTENT, content))
    })?;
    if changes.iter().any(Change::changes_the_size) {
        page.measure_later(ids);
    }
    Ok(())
}

pub fn one(page: &mut Page, active: &Active, attribute: Keyword, value: &Value, ids: &[Uuid]) -> Result<()> {
    match change(&active.fonts, attribute.name(), value)? {
        Some(change) => write(page, &active.fonts, &[change], ids),
        None => Ok(()),
    }
}

/// One of the values of a text style, by its name.
pub fn part(page: &mut Page, active: &Active, name: &str, value: &Value, ids: &[Uuid]) -> Result<()> {
    let value = value.get(Keyword::new(name));
    if value.truthy() {
        one(page, active, Keyword::new(name), &value, ids)
    } else {
        Ok(())
    }
}

pub fn typography(page: &mut Page, active: &Active, value: &Value, ids: &[Uuid]) -> Result<()> {
    let Some(parts) = value.as_map() else { return Ok(()) };
    let mut changes = Vec::new();
    for name in PARTS {
        let value = parts.get(Keyword::new(name));
        if value.truthy() {
            changes.extend(change(&active.fonts, name, value)?);
        }
    }
    write(page, &active.fonts, &changes, ids)
}
