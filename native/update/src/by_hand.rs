// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A layer that changes as when a person does it: `update-shapes` of the page without `:ignore-touched`. The layer of a copy says that it is not as its
//! component, and what was given by a token is not any more.

use anyhow::Result;
use penpot_sync_engine::apply::{apply, settle_grids};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::model::{Action, Operation};
use penpot_sync_engine::value::{Shape, Value};

use crate::hugging::collapsed;
use crate::layers::Layers;
use crate::untied::without_tokens;

fn write(layers: &mut Layers, id: Uuid, attribute: Keyword, value: Value) -> Result<()> {
    let operation = Operation::Set {
        attribute,
        value,
        ignore_touched: Some(false),
        ignore_geometry: Some(false),
    };
    let operations = vec![operation];
    apply(layers.objects, &Action::Modify { id, operations })?;
    *layers.changed = true;
    Ok(())
}

pub fn edit(layers: &mut Layers, id: Uuid, attribute: Keyword, value: Value) -> Result<()> {
    let Some(before) = layers.objects.get(id).cloned() else {
        return Ok(());
    };
    if before.get(attribute) == value {
        return Ok(());
    }
    write(layers, id, attribute, value)?;
    if attribute == kw::CONTENT {
        layers.texts.insert(id);
    }
    let after: Option<&Shape> = layers.objects.get(id).map(|layer| layer.as_ref());
    let tokens = after.map(|after| without_tokens(&before, after, &[attribute], &[])).transpose()?;
    match tokens.flatten() {
        Some(tokens) => write(layers, id, kw::APPLIED_TOKENS, tokens),
        None => Ok(()),
    }
}

/// `update-shape-flags`, for what is seen: the board where it is may not follow any more what fills it, and a grid takes it from its cell, or gives it one,
/// before its page is laid out.
pub fn show(layers: &mut Layers, id: Uuid, hidden: bool) -> Result<()> {
    edit(layers, id, kw::HIDDEN, hidden.into())?;
    let parent = layers.objects.get(id).and_then(|layer| layer.parent_id());
    let Some(parent) = parent.and_then(|parent| layers.objects.get(parent)).cloned() else {
        return Ok(());
    };
    for side in collapsed(layers.objects, &parent) {
        edit(layers, parent.id(), side, kw::FIX.into())?;
    }
    *layers.changed |= settle_grids(layers.objects, &[id, parent.id()])?;
    Ok(())
}
