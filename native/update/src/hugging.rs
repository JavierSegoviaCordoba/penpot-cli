// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.
//! Boards that take the size of children that fill them: Penpot fixes their size when one of these is hidden or shown. `change-h-sizing?` and
//! `change-v-sizing?` of `app.common.types.shape.layout`, and `fix-hug-parents-sizing` of the page.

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
}
