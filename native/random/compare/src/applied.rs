// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `src/apply/token_groups.rs` of the engine, through a change of the tokens of a layer.

use penpot_sync_engine::apply::apply;
use penpot_sync_engine::cljs::kw;
use penpot_sync_engine::model::{Action, Objects, Operation};
use penpot_sync_engine::refused::Result;
use penpot_sync_engine::value::{Map, Value};

use crate::cells::shape;

pub fn ask(function: &str, args: &[Value]) -> super::Answer {
    let ("set-tokens", [layer, tokens]) = (function, args) else {
        return None;
    };
    Some(set_tokens(layer, tokens))
}

fn set_tokens(layer: &Value, tokens: &Value) -> Result<Value> {
    let layer = shape(layer);
    let id = layer.id();
    let mut objects = Objects::default();
    objects.set(id, layer);
    let operations = vec![Operation::Set {
        attribute: kw::APPLIED_TOKENS,
        value: tokens.clone(),
        ignore_touched: None,
        ignore_geometry: None,
    }];
    apply(&mut objects, &Action::Modify { id, operations })?;
    let layer = objects.get(id).expect("the layer");
    let mut answer = Map::default();
    for key in [kw::TOUCHED, kw::APPLIED_TOKENS, kw::REMOTE_SYNCED] {
        if let Some(value) = layer.find(key) {
            answer.set(key, value.clone());
        }
    }
    Ok(Value::Map(answer.into()))
}
