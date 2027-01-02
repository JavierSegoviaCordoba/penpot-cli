// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What makes two layers of two components the same one: the names and the kinds of it and of what is around it. `add-unique-path` of
//! `app.common.logic.variants`.

use std::fmt::Write;
use std::sync::Arc;

use rustc_hash::FxHashMap;

use crate::cljs::{Uuid, kw};
use crate::model::Objects;
use crate::model::tree::with_children_ids;
use crate::value::Shape;

/// `generate-path`
fn path(objects: &Objects, base: Uuid, shape: &Shape) -> String {
    let mut all = String::new();
    let mut now = Some(shape);
    while let Some(layer) = now.filter(|layer| layer.id() != base) {
        let kind = match layer.kind().map(|kind| kind.name()) {
            Some("frame" | "group") => "container",
            Some("rect" | "circle" | "bool" | "path") => "shape",
            kind => kind.unwrap_or_default(),
        };
        let name = layer.get(kw::NAME);
        let _ = write!(all, " {}:{kind}", name.as_text().unwrap_or_default());
        now = layer.parent_id().and_then(|id| objects.get(id)).map(Arc::as_ref);
    }
    all
}

/// The layers inside of `base` with their paths. The ones with the same path have a number, from the last one on.
pub fn paths(objects: &Objects, base: Uuid) -> Vec<(String, Arc<Shape>)> {
    let mut seen: FxHashMap<String, usize> = FxHashMap::default();
    let ids = with_children_ids(objects, base).into_iter().rev();
    let layers = ids.filter_map(|id| objects.get(id)).map(|shape| {
        let path = path(objects, base, shape);
        let number = seen.entry(path.clone()).and_modify(|number| *number += 1).or_insert(1);
        (format!("{path}-{number}"), shape.clone())
    });
    layers.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cljs::Keyword;
    use crate::value::Value;

    #[test]
    fn the_same_name_twice_has_numbers_and_a_group_is_as_a_board() {
        let layer = |id: u64, parent: u64, kind: &str, children: &[u64]| -> Shape {
            let children = children.iter().map(|id| Uuid::numbered(*id).into()).collect();
            let attributes = [
                (kw::ID, Uuid::numbered(id).into()),
                (kw::PARENT_ID, Uuid::numbered(parent).into()),
                (kw::TYPE, Keyword::new(kind).into()),
                (kw::NAME, Value::from("Example")),
                (kw::SHAPES, Value::vector(children)),
            ];
            attributes.into_iter().collect()
        };
        let page = |kind: &str| {
            let mut page = Objects::default();
            page.set(Uuid::numbered(1), layer(1, 1, "frame", &[2, 3]));
            page.set(Uuid::numbered(2), layer(2, 1, kind, &[]));
            page.set(Uuid::numbered(3), layer(3, 1, kind, &[4]));
            page.set(Uuid::numbered(4), layer(4, 3, "text", &[]));
            let paths = paths(&page, Uuid::numbered(1));
            paths.into_iter().map(|(path, layer)| (path, layer.id())).collect::<Vec<_>>()
        };
        let found = page("frame");
        assert_eq!(found, page("group"));
        let path = |id: u64| found.iter().find(|(_, found)| *found == Uuid::numbered(id)).unwrap().0.as_str();
        assert_eq!(path(3), " Example:container-1");
        assert_eq!(path(2), " Example:container-2");
        assert_eq!(path(4), " Example:text Example:container-1");
    }
}
