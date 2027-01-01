// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Lays out several boards of a page at once, as Penpot does in the pages that are not open: `set-objects-modifiers` of `app.common.geom.modifiers`.

use super::auto::{find_auto, merge, size_auto};
use super::board::lay_out_all;
use super::bounds_map::BoundsMap;
use super::reflow::resolve_tree;
use crate::cljs::{Uuid, kw};
use crate::geom::{Tree, set_children_modifiers};
use crate::model::Objects;
use crate::model::tree::{is_kind, parent_ids};
use crate::refused::Result;

/// What moves when these layers are laid out again and nothing else changes.
pub fn reflow(objects: &Objects, ids: &[Uuid]) -> Result<Tree> {
    lay_out_roots(objects, Tree::default(), ids)
}

/// What moves when these layers change, with what follows them. Nothing is rounded to whole points.
pub fn follow(objects: &Objects, changed: Tree) -> Result<Tree> {
    let is_moved_board = |id: &Uuid| {
        objects
            .get(*id)
            .is_some_and(|shape| is_kind(shape, kw::FRAME) && shape.frame_id() == Some(Uuid::ZERO))
            && changed[id].only_moves()
    };
    let laid_out: Vec<Uuid> = changed
        .keys()
        .copied()
        .filter(|id| !changed[id].is_empty() && !is_moved_board(id))
        .collect();
    lay_out_roots(objects, changed, &laid_out)
}

fn lay_out_roots(objects: &Objects, mut tree: Tree, laid_out: &[Uuid]) -> Result<Tree> {
    let map = BoundsMap::new(objects);
    let changed: Vec<Uuid> = tree.keys().copied().collect();
    for parent in resolve_trees(objects, &changed).into_iter().filter_map(|id| objects.get(id)) {
        set_children_modifiers(&mut tree, objects, parent, parent.children(), &|shape| map.get(shape.id()))?;
    }
    let map = map.transform(&tree);
    let ids = resolve_trees(objects, laid_out);
    let mut moved = Tree::default();
    lay_out_all(&mut moved, objects, &map, &ids)?;
    merge(&mut tree, &moved);
    size_auto(&mut tree, &find_auto(objects, &ids), objects, map.transform(&moved))?;
    Ok(tree)
}

/// `resolve-tree` of several layers: no root is inside of another one.
fn resolve_trees(objects: &Objects, ids: &[Uuid]) -> Vec<Uuid> {
    let mut roots: Vec<(Uuid, Vec<Uuid>)> = Vec::new();
    for id in ids.iter().filter(|id| **id != Uuid::ZERO) {
        let tree = resolve_tree(objects, *id);
        let Some(root) = tree.first().copied() else { continue };
        let above = parent_ids(objects, root);
        if roots.iter().any(|(known, _)| *known == root || above.contains(known)) {
            continue;
        }
        roots.retain(|(known, _)| !parent_ids(objects, *known).contains(&root));
        roots.push((root, tree));
    }
    roots.into_iter().flat_map(|(_, tree)| tree).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Modifiers;
    use crate::transit;
    use crate::value::{Point, Pool, Value};

    const ROW: u8 = 1;
    const FIRST: u8 = 2;
    const SECOND: u8 = 3;

    fn id(id: u8) -> Uuid {
        Uuid::parse(&format!("00000000-0000-0000-0000-00000000000{id}")).unwrap()
    }

    fn layer(own: u8, parent: u8, x: u8, width: u8, more: &str) -> String {
        let (key, parent, right) = (id(own), id(parent), x + width);
        let point = |x: u8, y: u8| format!(r#"["~#point",["^ ","~:x",{x},"~:y",{y}]]"#);
        let corners = [point(x, 0), point(right, 0), point(right, 20), point(x, 20)].join(",");
        let rect = format!(r#"["~#rect",["^ ","~:x",{x},"~:y",0,"~:width",{width},"~:height",20,"~:x1",{x},"~:y1",0,"~:x2",{right},"~:y2",20]]"#);
        let place = format!(r#""~:id","~u{key}","~:parent-id","~u{parent}","~:frame-id","~u{parent}","~:selrect",{rect},"~:points",[{corners}]"#);
        format!(r#""~u{key}",["~#shape",["^ ",{place},{more}]]"#)
    }

    /// A row as wide as its two layers, which are 10 apart, when the first one has just grown from 20 to 30.
    fn page() -> Objects {
        let row = r#""~:type","~:frame","~:layout","~:flex","~:layout-flex-dir","~:row","~:layout-gap",["^ ","~:column-gap",10,"~:row-gap",0],"~:layout-item-h-sizing","~:auto","~:layout-item-v-sizing","~:fix","~:layout-justify-content","~:start","~:layout-align-items","~:start","~:layout-align-content","~:start","~:layout-wrap-type","~:nowrap","~:shapes",["~u00000000-0000-0000-0000-000000000003","~u00000000-0000-0000-0000-000000000002"]"#;
        let root = r#""~:type","~:frame","~:shapes",["~u00000000-0000-0000-0000-000000000001"]"#;
        let rect = r#""~:type","~:rect""#;
        let all = [
            layer(0, 0, 0, 200, root),
            layer(ROW, 0, 0, 60, row),
            layer(FIRST, ROW, 0, 30, rect),
            layer(SECOND, ROW, 30, 30, rect),
        ];
        let read = transit::read(&format!(r#"["^ ",{}]"#, all.join(",")), &mut Pool::default()).unwrap();
        let Value::Map(map) = read else { panic!("a map") };
        Objects::new(map).unwrap()
    }

    fn corner(tree: &Tree, layer: u8, at: Point) -> Point {
        at.transform(&tree.get(&id(layer)).map_or(crate::value::Matrix::UNIT, Modifiers::matrix))
    }

    #[test]
    fn a_row_opens_and_grows() {
        let tree = reflow(&page(), &[id(SECOND), id(ROW), id(0)]).unwrap();
        assert_eq!(corner(&tree, SECOND, Point::new(30.0, 0.0)), Point::new(40.0, 0.0));
        assert!(corner(&tree, ROW, Point::new(60.0, 20.0)).close(Point::new(70.0, 20.0)));
        assert!(reflow(&page(), &[id(0)]).unwrap().is_empty());
    }

    #[test]
    fn what_changes_moves_the_rest() {
        let page = page();
        let wider = Modifiers::change_size(page.get(id(FIRST)).unwrap(), Some(40.0), None).unwrap();
        let tree = follow(&page, Tree::from_iter([(id(FIRST), wider)])).unwrap();
        assert!(corner(&tree, SECOND, Point::new(30.0, 0.0)).close(Point::new(50.0, 0.0)));
        assert!(corner(&tree, ROW, Point::new(60.0, 20.0)).close(Point::new(80.0, 20.0)));
    }
}
