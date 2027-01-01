// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What the file has that is not a layer of a page, against the one that the page of Penpot left.

use std::path::Path;
use std::sync::Arc;

use anyhow::Result;
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::value::{Pool, Value};
use penpot_update::Open;

/// `run`: its folder is beside the file that the page left.
pub fn compare(open: &Open, run: &Path) -> Result<()> {
    let path = run.with_file_name("page.transit");
    if !path.exists() {
        return Ok(());
    }
    let theirs = crate::read(&path, &mut Pool::default())?;
    let data = match theirs.get(kw::DATA) {
        Value::Nil => theirs,
        data => data,
    };
    let (ours, theirs) = (without_layers(&open.data(), open), without_layers(&data, open));
    let different = different(&ours, &theirs);
    println!("== the rest of the file: {}", if different.is_empty() { "equal" } else { "DIFFERENT" });
    different.iter().for_each(|key| println!("  {key}"));
    Ok(())
}

fn without_layers(data: &Value, open: &Open) -> Value {
    let Value::Map(mut data) = data.clone() else { return Value::Nil };
    let Value::Map(mut pages) = data.get(kw::PAGES_INDEX).clone() else {
        return Value::Nil;
    };
    for page in &open.pages {
        if let Value::Map(mut page_data) = pages.get(page.id).clone() {
            Arc::make_mut(&mut page_data).remove(&kw::OBJECTS.into());
            Arc::make_mut(&mut pages).insert(page.id.into(), Value::Map(page_data));
        }
    }
    Arc::make_mut(&mut data).set(kw::PAGES_INDEX, Value::Map(pages));
    Value::Map(data)
}

/// The keys of the file that are not equal, and in the ones with ids, which ids.
fn different(ours: &Value, theirs: &Value) -> Vec<String> {
    let mut found = Vec::new();
    for key in keys(ours, theirs) {
        let (a, b) = (ours.get(key), theirs.get(key));
        if a == b {
            continue;
        }
        let ids: Vec<Uuid> = [&a, &b]
            .into_iter()
            .filter_map(Value::as_map)
            .flat_map(|map| map.iter().filter_map(|(id, _)| id.as_uuid()))
            .collect();
        let odd = |map: &Value, id: Uuid| map.as_map().map(|map| map.get(id).clone());
        let first = ids.iter().filter(|id| odd(&a, **id) != odd(&b, **id));
        let inside: Vec<String> = first
            .map(|id| {
                let (a, b) = (odd(&a, *id).unwrap_or_default(), odd(&b, *id).unwrap_or_default());
                keys(&a, &b)
                    .into_iter()
                    .filter(|key| a.get(*key) != b.get(*key))
                    .map(Keyword::name)
                    .collect::<Vec<_>>()
                    .join(",")
            })
            .collect();
        found.push(format!("{}: {} {:?}", key.name(), inside.len(), inside.first()));
    }
    found
}

fn keys(a: &Value, b: &Value) -> Vec<Keyword> {
    let mut keys: Vec<Keyword> = [a, b]
        .into_iter()
        .filter_map(Value::as_map)
        .flat_map(|map| map.iter().filter_map(|(key, _)| key.as_keyword()))
        .collect();
    keys.sort_unstable();
    keys.dedup();
    keys
}
