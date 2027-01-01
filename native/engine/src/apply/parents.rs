// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Measures again the groups of some layers and of what is above them: `resize-parents` of `app.common.files.changes-builder`.

use super::groups::{groups_of, measured};
use crate::cljs::{Keyword, Uuid, kw};
use crate::geom::number::close;
use crate::model::Objects;
use crate::refused::Result;
use crate::value::{Shape, Value};

/// The inner groups first. What changes less than Penpot sees stays as it was. Gives the groups that changed.
pub fn resize_parents(objects: &mut Objects, ids: &[Uuid]) -> Result<Vec<Uuid>> {
    let mut changed = Vec::new();
    for id in groups_of(objects, ids) {
        let Some(group) = objects.get(id).cloned() else { continue };
        let Some(after) = measured(objects, &group)? else { continue };
        let mut kept = group.as_ref().clone();
        let different = |(key, before): &(Keyword, Value)| !same(&group, &after, *key, before);
        let keys: Vec<Keyword> = group.attributes().iter().filter(|one| different(one)).map(|(key, _)| *key).collect();
        if keys.is_empty() {
            continue;
        }
        for key in keys {
            match after.get(key) {
                Value::Nil => kept.remove(key),
                value => kept.set(key, value),
            }
        }
        objects.set(id, kept);
        changed.push(id);
    }
    Ok(changed)
}

fn same(group: &Shape, after: &Shape, key: Keyword, before: &Value) -> bool {
    let now = after.get(key);
    if let (Some(before), Some(now)) = (before.as_number(), now.as_number()) {
        return close(before, now);
    }
    if let (Some(before), Some(now)) = (before.as_matrix(), now.as_matrix()) {
        return before.close(&now);
    }
    match key {
        kw::POINTS => match (group.points(), after.points()) {
            (Some(before), Some(now)) => before.iter().zip(&now).all(|(a, b)| a.close(*b)),
            (before, now) => before == now,
        },
        kw::SELRECT => match (group.selrect(), after.selrect()) {
            (Some(before), Some(now)) => before.numbers().into_iter().zip(now.numbers()).take(4).all(|(a, b)| close(a, b)),
            (before, now) => before == now,
        },
        _ => *before == now,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transit;
    use crate::value::Pool;

    fn id(id: u8) -> Uuid {
        Uuid::parse(&format!("00000000-0000-0000-0000-00000000000{id}")).unwrap()
    }

    fn layer(own: u8, parent: u8, width: f64, more: &str) -> String {
        let (key, parent) = (id(own), id(parent));
        let point = |x: f64, y: u8| format!(r#"["~#point",["^ ","~:x",{x},"~:y",{y}]]"#);
        let corners = [point(0.0, 0), point(width, 0), point(width, 20), point(0.0, 20)].join(",");
        let rect = format!(r#"["~#rect",["^ ","~:x",0,"~:y",0,"~:width",{width},"~:height",20,"~:x1",0,"~:y1",0,"~:x2",{width},"~:y2",20]]"#);
        let place = format!(r#""~:id","~u{key}","~:parent-id","~u{parent}","~:selrect",{rect},"~:points",[{corners}],"~:width",{width}"#);
        format!(r#""~u{key}",["~#shape",["^ ",{place},{more}]]"#)
    }

    /// A group of 30 inside of another one, with a layer of `width`.
    fn page(width: f64) -> Objects {
        let group = |inside: u8| format!(r#""~:type","~:group","~:shapes",["~u{}"]"#, id(inside));
        let all = [
            layer(1, 0, 30.0, &group(2)),
            layer(2, 1, 30.0, &group(3)),
            layer(3, 2, width, r#""~:type","~:rect""#),
        ];
        let read = transit::read(&format!(r#"["^ ",{}]"#, all.join(",")), &mut Pool::default()).unwrap();
        let Value::Map(map) = read else { panic!("a map") };
        Objects::new(map).unwrap()
    }

    #[test]
    fn groups_go_with_what_they_have() {
        let mut page = page(40.0);
        assert_eq!(resize_parents(&mut page, &[id(3)]).unwrap(), [id(2), id(1)]);
        assert_eq!(page.get(id(1)).unwrap().selrect().unwrap().width, 40.0);
    }

    #[test]
    fn a_hair_changes_nothing() {
        assert!(resize_parents(&mut page(30.0004), &[id(3)]).unwrap().is_empty());
    }
}
