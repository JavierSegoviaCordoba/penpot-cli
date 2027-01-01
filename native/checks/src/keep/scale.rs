// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What goes with the size of its frame: a photo of 20 with a drawing of 600 is not right.

use penpot_sync_engine::cljs::{Keyword, kw};
use penpot_sync_engine::component::in_copy;
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::value::{Rect, Shape};

use crate::design::Main;
use crate::plain::{is_frame, is_text, selrect, turned};

/// Less than this is a side without size.
const LEAST: f64 = 0.01;

/// A start and a length.
type Along = (f64, f64);

/// Along one side, by its constraint: what Penpot does when the frame gets another size. Nil when the length does not depend on the frame.
fn along(how: Option<Keyword>, frame: Along, main: Along, main_frame: Along) -> Option<Along> {
    let how = how?;
    if how == kw::SCALE {
        let scale = frame.1 / main_frame.1;
        Some((frame.0 + scale * (main.0 - main_frame.0), scale * main.1))
    } else if how == kw::LEFTRIGHT || how == kw::TOPBOTTOM {
        Some((frame.0 + (main.0 - main_frame.0), (main.1 + frame.1) - main_frame.1))
    } else {
        None
    }
}

fn stretches(constraint: Option<Keyword>) -> bool {
    constraint.is_some_and(|constraint| [kw::SCALE, kw::LEFTRIGHT, kw::TOPBOTTOM].contains(&constraint))
}

fn keyword(shape: &Shape, key: Keyword) -> Option<Keyword> {
    shape.get(key).as_keyword()
}

/// Whether the size of the layer goes with the one of its frame, and nothing else gives it: no layout, no letters, nothing turned.
fn tied(shape: &Shape, parent: &Shape) -> bool {
    (stretches(keyword(shape, kw::CONSTRAINTS_H)) || stretches(keyword(shape, kw::CONSTRAINTS_V)))
        && in_copy(shape)
        && is_frame(parent)
        && !is_text(shape)
        && (!parent.has(kw::LAYOUT) || shape.has(kw::LAYOUT_ITEM_ABSOLUTE))
        && !turned(shape)
        && !turned(parent)
}

/// Where a layer goes in its frame, from its layer in the component and the frame of that one.
fn in_scale(shape: &Shape, parent: &Shape, main: &Shape, main_parent: &Shape) -> Option<Rect> {
    let (now, frame, own, around) = (selrect(shape)?, selrect(parent)?, selrect(main)?, selrect(main_parent)?);
    if [own.width, own.height, around.width, around.height].iter().any(|side| *side <= LEAST) {
        return None;
    }
    let side = |of: fn(&Rect) -> Along, constraint, sizing| {
        let hugs = shape.has(kw::LAYOUT) && keyword(shape, sizing) == Some(kw::AUTO);
        if shape.get(constraint) != main.get(constraint) || hugs {
            return None;
        }
        along(keyword(shape, constraint), of(&frame), of(&own), of(&around))
    };
    let across = side(|rect| (rect.x, rect.width), kw::CONSTRAINTS_H, kw::LAYOUT_ITEM_H_SIZING);
    let down = side(|rect| (rect.y, rect.height), kw::CONSTRAINTS_V, kw::LAYOUT_ITEM_V_SIZING);
    if (across.is_none() && down.is_none()) || across.iter().chain(&down).any(|(_, length)| *length <= LEAST) {
        return None;
    }
    let (x, width) = across.unwrap_or((now.x, now.width));
    let (y, height) = down.unwrap_or((now.y, now.height));
    Some(Rect {
        x,
        y,
        width,
        height,
        x1: x,
        y1: y,
        x2: x + width,
        y2: y + height,
    })
}

/// Whether a layer is not where it goes.
fn off(is: &Rect, to: &Rect) -> bool {
    let far = |is: f64, to: f64, side: f64| (is - to).abs() > f64::max(0.6, 0.01 * side);
    far(is.width, to.width, to.width) || far(is.height, to.height, to.height) || far(is.x, to.x, to.width) || far(is.y, to.y, to.height)
}

/// The place and size that a tied layer should have, or nil when it is right. `main_of`: the one that a layer follows.
pub fn out_of_scale<'a>(objects: &Objects, shape: &Shape, main_of: impl Fn(&Shape) -> Option<Main<'a>>) -> Option<Rect> {
    let parent = objects.get(shape.parent_id()?)?;
    if !tied(shape, parent) {
        return None;
    }
    let now = selrect(shape)?;
    selrect(parent)?;
    let main = main_of(shape)?;
    let to = in_scale(shape, parent, &main.shape, main.parent()?)?;
    off(&now, &to).then_some(to)
}
