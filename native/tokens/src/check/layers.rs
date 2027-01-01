// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Compares the layers of a page with the ones that Penpot left, when both wrote the same tokens in the same layers.

use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::model::{ContainerId, File, Files, Objects};
use penpot_sync_engine::refused::{Refused, Result};
use penpot_sync_engine::value::{Map, Shape, Value};

use super::Report;
use crate::fonts::{Font, Fonts, Variant};
use crate::write::{Active, write};

/// The fonts as Penpot has them in its `fontsdb`.
pub fn read_fonts(fonts: &Value) -> Result<Fonts> {
    let text = |value: &Value, key: Keyword| {
        let value = value.get(key);
        value
            .as_text()
            .map(str::to_owned)
            .ok_or_else(|| Refused::new("a font is not written as Penpot does"))
    };
    let variant = |variant: &Value| {
        Ok(Variant {
            id: text(variant, kw::ID)?,
            weight: text(variant, Keyword::new("weight"))?,
            style: text(variant, Keyword::new("style"))?,
        })
    };
    let font = |font: &Value| {
        let variants = font.get(Keyword::new("variants"));
        Ok(Font {
            id: text(font, kw::ID)?,
            family: text(font, Keyword::new("family"))?,
            variants: variants.items().unwrap_or_default().iter().map(variant).collect::<Result<_>>()?,
        })
    };
    fonts.items().unwrap_or_default().iter().map(font).collect::<Result<_>>().map(Fonts)
}

/// The id of a shadow is another one each time.
fn without_ids(shadows: &Value) -> Value {
    let plain = |shadow: &Value| match shadow {
        Value::Map(map) => Value::Map(Arc::new(map.iter().filter(|(key, _)| *key != kw::ID.into()).cloned().collect::<Map>())),
        other => other.clone(),
    };
    match shadows.items() {
        Some(shadows) => Value::vector(shadows.iter().map(plain).collect()),
        None => shadows.clone(),
    }
}

/// The attributes that are not the same in two layers.
fn attributes(ours: &Shape, theirs: &Shape, ignored: &[Keyword]) -> Vec<Keyword> {
    let keys: BTreeSet<Keyword> = ours.attributes().iter().chain(&theirs.attributes()).map(|(key, _)| *key).collect();
    let same = |key: &Keyword| match *key {
        kw::SHADOW => without_ids(&ours.get(*key)) == without_ids(&theirs.get(*key)),
        key => ours.get(key) == theirs.get(key),
    };
    keys.into_iter().filter(|key| !ignored.contains(key) && !same(key)).collect()
}

fn compare_pages(ours: &Objects, theirs: &Objects, ignored: &[Keyword], report: &mut Report) {
    let ids: HashSet<Uuid> = ours.ids().chain(theirs.ids()).collect();
    for id in ids {
        let (Some(our), Some(their)) = (ours.get(id), theirs.get(id)) else {
            report.different.push(format!("{id} is only in one of the two"));
            continue;
        };
        let different = if Arc::ptr_eq(our, their) {
            Vec::new()
        } else {
            attributes(our, their, ignored)
        };
        match different.first() {
            None => report.equal += 1,
            Some(first) => {
                let names: Vec<&str> = different.iter().map(|key| key.name()).collect();
                let (our, their) = (our.get(*first), their.get(*first));
                report
                    .different
                    .push(format!("{id} {}\n  ours   {our:?}\n  theirs {their:?}", names.join(" ")));
            }
        }
    }
}

/// `after` gives the layers of a page as Penpot left them. The first page of the file is the one that is open.
pub fn compare(files: &Files, file: &File, fonts: &Fonts, after: impl Fn(Uuid) -> Option<Objects>, report: &mut Report) -> Result<()> {
    let Some(active) = Active::of(files, file.id, fonts)? else {
        return Ok(());
    };
    let open = file.data(Keyword::new("pages")).items().and_then(|pages| pages.first()?.as_uuid());
    let current = open
        .and_then(|open| file.page(open))
        .ok_or_else(|| Refused::new("the file has no pages"))?;
    for page in file.containers() {
        let ContainerId::Page(id) = page.id else { continue };
        let theirs = after(id).ok_or_else(|| Refused::new("Penpot did not leave one of the pages"))?;
        let mut ours = page.objects.clone();
        match write(&active, id, &current.objects, &mut ours) {
            Err(why) => report.refused.push(format!("the page {id}: {why}")),
            // Penpot forgets where the words of a text are in the pages that are not open. Who lays the page out does it.
            Ok(_) => compare_pages(&ours, &theirs, if Some(id) == open { &[] } else { &[kw::POSITION_DATA] }, report),
        }
    }
    Ok(())
}
