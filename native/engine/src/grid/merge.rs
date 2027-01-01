// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The cells of a main in a copy: `remap-grid-cells` and `merge-cells`.

use rustc_hash::FxHashMap;

use super::cells::{Cells, shapes};
use crate::cljs::{Uuid, kw};
use crate::value::{Map, Value};

/// The cells with other layers. The ones that are not in `ids` stay.
pub fn remap(cells: &mut Cells, ids: &FxHashMap<Uuid, Uuid>) {
    cells.change_all(|cell| {
        let other = |id: &Value| id.as_uuid().and_then(|id| ids.get(&id)).map_or_else(|| id.clone(), |id| (*id).into());
        let found = shapes(cell).iter().filter(|id| !id.is_nil()).map(other).collect();
        cell.set(kw::SHAPES, Value::vector(found));
    });
}

/// The cells of the copy with what the ones of the main say, all but their place. The main does not add nor take away any.
pub fn merge(main: &Cells, mut copy: Cells) -> Cells {
    const PLACE: [crate::cljs::Keyword; 4] = [kw::ROW, kw::COLUMN, kw::ROW_SPAN, kw::COLUMN_SPAN];
    for (id, from) in main.iter() {
        copy.change(id, |cell| {
            let said = from.iter().filter(|(key, _)| !PLACE.iter().any(|place| *key == Value::Keyword(*place)));
            said.for_each(|(key, value)| patch(cell, key, value));
        });
    }
    copy
}

/// `patch-object`.
fn patch(into: &mut Map, key: &Value, value: &Value) {
    match value {
        Value::Nil => into.remove(key),
        Value::Map(changes) => {
            let mut inner = into.find(key).and_then(Value::as_map).cloned().unwrap_or_default();
            changes.iter().for_each(|(key, value)| patch(&mut inner, key, value));
            into.insert(key.clone(), Value::Map(inner.into()));
        }
        _ => into.insert(key.clone(), value.clone()),
    }
}
