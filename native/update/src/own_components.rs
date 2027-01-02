// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A file with components of its own. When one of their layers changes, Penpot syncs its copies in the same file, as `watch-component-changes` of
//! frontend/src/app/main/data/workspace/libraries.cljs, and this program does not: the copies would stay as they were, so the file is refused.

use std::sync::Arc;

use anyhow::Result;
use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::component::sync_group;
use penpot_sync_engine::model::{Files, Objects, tree};
use penpot_sync_engine::value::Shape;

use crate::open::Open;
use crate::stopped::Stopped;

pub fn check(open: &Open, before: &Files) -> Result<()> {
    let file = &before[&open.id];
    for page in open.pages.iter().filter(|page| page.changed) {
        let Some(old) = file.page(page.id) else { continue };
        if let Some(main) = changed_main(&old.objects, &page.objects) {
            return Err(Stopped::unsupported(format!(
                "the component {main} of the file itself changes, and to make its copies in the same file follow it is not done yet"
            )));
        }
    }
    Ok(())
}

/// The main of a component with something in it that changed: `components-changed` of `app.common.files.changes`.
fn changed_main(before: &Objects, after: &Objects) -> Option<Uuid> {
    let (ids, gone) = (after.ids(), before.ids().filter(|id| !after.contains(*id)));
    ids.chain(gone).find_map(|id| {
        let (old, new) = (before.get(id), after.get(id));
        let is_same = old.zip(new).is_some_and(|(old, new)| Arc::ptr_eq(old, new) || !is_other(old, new));
        let objects = if new.is_some() { after } else { before };
        if is_same { None } else { main_of(objects, id) }
    })
}

/// Whether something that the copies take from it is different.
fn is_other(old: &Shape, new: &Shape) -> bool {
    let kind = new.kind();
    let keys = old.attributes().into_iter().chain(new.attributes()).map(|(key, _)| key);
    keys.filter(|key| {
        matches!(
            *key,
            kw::SHAPES | kw::SHAPE_REF | kw::APPLIED_TOKENS | kw::COMPONENT_ID | kw::COMPONENT_FILE | kw::COMPONENT_ROOT
        ) || sync_group(kind, *key).is_some()
    })
    .any(|key| old.get(key) != new.get(key))
}

fn main_of(objects: &Objects, id: Uuid) -> Option<Uuid> {
    let is_main = |id: &Uuid| objects.get(*id).is_some_and(|layer| layer.get(kw::MAIN_INSTANCE).truthy());
    std::iter::once(id).chain(tree::parent_ids(objects, id)).find(is_main)
}

#[cfg(test)]
mod tests {
    use penpot_sync_engine::cljs::Keyword;
    use penpot_sync_engine::value::Value;

    use super::*;

    #[test]
    fn a_change_inside_of_a_main_counts_and_one_outside_or_of_a_plugin_does_not() {
        let [main, inside, outside] = [1, 2, 3].map(Uuid::numbered);
        let layer = |id: Uuid, parent: Uuid| -> Shape {
            let attributes = [
                (kw::ID, Value::from(id)),
                (kw::PARENT_ID, parent.into()),
                (kw::TYPE, Keyword::new("rect").into()),
            ];
            attributes.into_iter().collect()
        };
        let mut before = Objects::default();
        for (id, parent) in [(Uuid::ZERO, Uuid::ZERO), (main, Uuid::ZERO), (inside, main), (outside, Uuid::ZERO)] {
            before.set(id, layer(id, parent));
        }
        before.update(main, |layer| layer.set(kw::MAIN_INSTANCE, true));
        let with = |id: Uuid, key, value: Value| {
            let mut after = before.clone();
            after.update(id, |layer| layer.set(key, value));
            changed_main(&before, &after)
        };
        assert_eq!(with(inside, kw::FILLS, 1.0.into()), Some(main));
        assert_eq!(with(outside, kw::FILLS, 1.0.into()), None);
        assert_eq!(with(inside, Keyword::new("plugin-data"), 1.0.into()), None);
        let mut after = before.clone();
        after.remove(inside);
        assert_eq!(changed_main(&before, &after), Some(main));
    }
}
