// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.
//! What Penpot writes besides what somebody asked: in a copy, which groups are not as its component any more, and in every layer, the tokens whose value
//! it does not have any more. It is the last part of `generate-update-shapes`.

use penpot_sync_engine::apply::apply;
use penpot_sync_engine::cljs::{Keyword, Uuid};
use penpot_sync_engine::model::{Action, Objects, Operation};
use penpot_sync_engine::refused::Result;
use penpot_sync_engine::value::{Shape, Value};
use penpot_update::untied::without_tokens;
use rustc_hash::FxHashMap;

use crate::properties::key;

#[derive(Clone, Copy, Default)]
pub struct Way<'a> {
    /// The sides of the padding or of the margin that somebody said.
    pub sides: &'a [Keyword],
    /// The layers of a copy that only go with it: `ignore-tree`.
    pub still: Option<&'a FxHashMap<Uuid, bool>>,
}

/// Writes again what changed in `ids`, as something that a person did. `objects` has it already, without its marks.
pub fn mark(before: &Objects, objects: &mut Objects, ids: &[Uuid], way: Way) -> Result<()> {
    for id in ids {
        let (Some(was), Some(is)) = (before.get(*id), objects.get(*id).cloned()) else {
            continue;
        };
        let changed = different(was, &is);
        if changed.is_empty() {
            continue;
        }
        let still = way.still.and_then(|still| still.get(id)).copied().unwrap_or_default();
        let set = |attribute: Keyword, value: Value| Operation::Set {
            attribute,
            value,
            ignore_touched: None,
            ignore_geometry: Some(still),
        };
        let mut operations: Vec<Operation> = changed.iter().map(|attribute| set(*attribute, is.get(*attribute))).collect();
        operations.extend(without_tokens(was, &is, &changed, way.sides)?.map(|tokens| Operation::Set {
            attribute: key("applied-tokens"),
            value: tokens,
            ignore_touched: None,
            ignore_geometry: None,
        }));
        objects.set(*id, was.clone());
        apply(objects, &Action::Modify { id: *id, operations })?;
    }
    Ok(())
}

/// The attributes that two layers do not have equal.
fn different(before: &Shape, after: &Shape) -> Vec<Keyword> {
    let all = [before, after].into_iter().flat_map(|layer| layer.attributes());
    let mut attributes: Vec<Keyword> = all.map(|(attribute, _)| attribute).collect();
    attributes.sort_unstable();
    attributes.dedup();
    attributes.retain(|attribute| before.get(*attribute) != after.get(*attribute));
    attributes
}
