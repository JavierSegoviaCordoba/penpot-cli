// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.
//! Boards that follow their children while these follow the board: Penpot fixes one of the two. `change-h-sizing?`, `fix-child-sizing` and
//! `fix-parent-sizing`, that say the same each one in its way.

use penpot_sync_engine::cljs::{Keyword, kw};
use penpot_sync_engine::component::{has_any_layout, has_layout, is_absolute};
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::value::Shape;

const SIDES: [Keyword; 2] = [kw::LAYOUT_ITEM_H_SIZING, kw::LAYOUT_ITEM_V_SIZING];

fn is(shape: &Shape, side: Keyword, name: &str) -> bool {
    shape.get(side).as_keyword().is_some_and(|value| value.name() == name)
}

/// Whether one child that fills that side is enough. None: the board has no direction, and nothing has to be fixed.
fn one_is_enough(parent: &Shape, side: Keyword) -> Option<bool> {
    if has_layout(parent, kw::GRID) {
        return Some(true);
    }
    let direction = parent.get(kw::LAYOUT_FLEX_DIR).as_keyword().map_or("", Keyword::name);
    match direction {
        "row" | "row-reverse" => Some(side == kw::LAYOUT_ITEM_H_SIZING),
        "column" | "column-reverse" => Some(side == kw::LAYOUT_ITEM_V_SIZING),
        _ => None,
    }
}

/// The sides of `parent` that cannot follow `children`, without the ones that are out of the layout.
fn sides_of_parent(parent: &Shape, children: &[&Shape]) -> Vec<Keyword> {
    let children: Vec<_> = children.iter().filter(|child| !is_absolute(child)).collect();
    let collapses = |side: &Keyword| {
        let mut fills = children.iter().map(|child| is(child, *side, "fill"));
        is(parent, *side, "auto")
            && match one_is_enough(parent, *side) {
                Some(true) => fills.any(|fills| fills),
                Some(false) => fills.all(|fills| fills),
                None => false,
            }
    };
    SIDES.into_iter().filter(collapses).collect()
}

fn children<'a>(objects: &'a Objects, parent: &Shape) -> Vec<&'a Shape> {
    parent
        .children()
        .iter()
        .filter_map(|id| objects.get(*id))
        .map(|child| child.as_ref())
        .collect()
}

/// `change-h-sizing?` and `change-v-sizing?`, for a board that loses or hides a child.
pub fn collapsed(objects: &Objects, parent: &Shape) -> Vec<Keyword> {
    let children = children(objects, parent);
    if children.iter().all(|child| is_absolute(child)) || !has_any_layout(parent) {
        return Vec::new();
    }
    sides_of_parent(parent, &children)
}

/// `change-h-sizing?` and `change-v-sizing?` of a board that has no other layers than these, which can be none.
pub fn collapsed_by(objects: &Objects, parent: &Shape) -> Vec<Keyword> {
    if !has_any_layout(parent) {
        return Vec::new();
    }
    sides_of_parent(parent, &children(objects, parent))
}

/// `fix-parent-sizing`, once the children say what they say.
pub fn fixed_parent(objects: &Objects, parent: &Shape) -> Vec<Keyword> {
    sides_of_parent(parent, &children(objects, parent))
}

/// `fix-child-sizing`: the sides of `child` that its parent, which is `parent` from now on, cannot give.
pub fn fixed_child(objects: &Objects, parent: &Shape, child: &Shape) -> Vec<Keyword> {
    let sides = sides_of_parent(parent, &children(objects, parent));
    let one = |side: &Keyword| is(parent, *side, "auto") && one_is_enough(parent, *side) == Some(true) && is(child, *side, "fill");
    let all = |side: &Keyword| one_is_enough(parent, *side) == Some(false) && sides.contains(side);
    SIDES.into_iter().filter(|side| one(side) || all(side)).collect()
}

#[cfg(test)]
mod tests {
    use penpot_sync_engine::cljs::Uuid;
    use penpot_sync_engine::value::Value;

    use super::*;

    fn board(direction: &str, width: &str) -> (Objects, Shape) {
        let keyword = Keyword::new;
        let ids: [Uuid; 3] = [1, 2, 3].map(Uuid::numbered);
        let mut objects = Objects::default();
        for (id, sizing) in [(ids[1], "fill"), (ids[2], "fix")] {
            let mut child = Shape::default();
            child.set(kw::ID, id);
            child.set(kw::LAYOUT_ITEM_H_SIZING, keyword(sizing));
            objects.set(id, child);
        }
        let mut parent = Shape::default();
        parent.set(kw::TYPE, kw::FRAME);
        parent.set(kw::LAYOUT, keyword("flex"));
        parent.set(kw::LAYOUT_FLEX_DIR, keyword(direction));
        parent.set(kw::LAYOUT_ITEM_H_SIZING, keyword(width));
        parent.set(kw::SHAPES, Value::vector(vec![ids[1].into(), ids[2].into()]));
        (objects, parent)
    }

    #[test]
    fn a_board_stops_following_children_that_fill_it() {
        let collapsed = |direction, width| {
            let (objects, parent) = board(direction, width);
            collapsed(&objects, &parent)
        };
        assert_eq!(collapsed("row", "auto"), [kw::LAYOUT_ITEM_H_SIZING]);
        assert!(collapsed("row", "fix").is_empty());
        // In a column only when all of them fill it.
        assert!(collapsed("column", "auto").is_empty());
    }

    #[test]
    fn only_the_child_that_fills_it_is_fixed() {
        let (objects, parent) = board("row", "auto");
        let [filling, fixed] = [0, 1].map(|at| objects.get(parent.children()[at]).unwrap());
        assert_eq!(fixed_child(&objects, &parent, filling), [kw::LAYOUT_ITEM_H_SIZING]);
        assert!(fixed_child(&objects, &parent, fixed).is_empty());
    }
}
