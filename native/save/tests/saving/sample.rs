// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Files with nothing of anybody: some pages with boards and what they have inside.

use std::sync::Arc;

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::value::{Map, Point, Rect, Shape, Value};

pub const PROJECT: u64 = 9_000;
/// The team of the project.
pub const TEAM: u64 = 9_001;

pub fn key(name: &str) -> Keyword {
    Keyword::new(name)
}

pub fn id(n: u64) -> Uuid {
    if n == 0 { Uuid::ZERO } else { Uuid::numbered(n) }
}

pub fn ids(all: impl IntoIterator<Item = u64>) -> Value {
    Value::vector(all.into_iter().map(|n| id(n).into()).collect())
}

/// The numbers of the page `p` of the file `f`, of a board of it, and of a layer of the board.
pub fn page_of(file: u64, page: u64) -> u64 {
    file * 1000 + page * 100
}

pub fn board_of(file: u64, page: u64, board: u64) -> u64 {
    page_of(file, page) + board * 10
}

pub fn layer(n: u64, name: &str, kind: &str, parent: u64, inside: &[u64]) -> Value {
    let (x, y) = (n as f64 * 0.1, n as f64 / 3.0);
    let rect = Rect::make(x, y, 20.0, 10.0);
    let corners = [(x, y), (x + 20.0, y), (x + 20.0, y + 10.0), (x, y + 10.0)];
    let frame = if kind == "frame" { parent } else { n / 10 * 10 };
    let mut layer: Shape = [
        (kw::ID, Value::from(id(n))),
        (kw::NAME, name.into()),
        (kw::TYPE, key(kind).into()),
        (kw::PARENT_ID, id(parent).into()),
        (kw::FRAME_ID, id(if parent == 0 { 0 } else { frame }).into()),
        (kw::X, x.into()),
        (kw::Y, y.into()),
        (kw::WIDTH, 20.0.into()),
        (kw::HEIGHT, 10.0.into()),
        (kw::SELRECT, rect.into()),
        (kw::POINTS, Value::vector(corners.map(|(x, y)| Point::new(x, y).into()).to_vec())),
        (key("opacity"), 1.0.into()),
    ]
    .into_iter()
    .collect();
    if kind == "frame" {
        layer.set(kw::SHAPES, ids(inside.iter().copied()));
    }
    Value::Shape(Arc::new(layer))
}

fn entries(all: impl IntoIterator<Item = (u64, Value)>) -> Value {
    Value::Map(Arc::new(all.into_iter().map(|(n, value)| (id(n).into(), value)).collect::<Map>()))
}

fn page(file: u64, page: u64) -> Value {
    let boards: Vec<u64> = (1..=3).map(|board| board_of(file, page, board)).collect();
    let mut layers = vec![(0, layer(0, "Root Frame", "frame", 0, &boards))];
    for board in &boards {
        let inside: Vec<u64> = (1..=3).map(|n| board + n).collect();
        layers.push((*board, layer(*board, &format!("Board {board}"), "frame", 0, &inside)));
        layers.extend(inside.iter().map(|n| (*n, layer(*n, &format!("Box {n}"), "rect", *board, &[]))));
    }
    Value::map([
        (kw::ID, id(page_of(file, page)).into()),
        (kw::NAME, format!("Page {page}").as_str().into()),
        (kw::OBJECTS, entries(layers)),
    ])
}

/// A file with two pages of three boards, a colour, and plugin data.
pub fn file(n: u64) -> Value {
    let pages = [1, 2].map(|at| page_of(n, at));
    let color = Value::map([
        (kw::ID, id(n * 1000 + 1).into()),
        (kw::NAME, "Main".into()),
        (kw::COLOR, "#102030".into()),
        (key("opacity"), 0.1.into()),
    ]);
    let data = Value::map([
        (kw::ID, id(n).into()),
        (kw::PAGES, ids(pages)),
        (kw::PAGES_INDEX, entries([1, 2].map(|at| (page_of(n, at), page(n, at))))),
        (kw::COLORS, entries([(n * 1000 + 1, color)])),
    ]);
    Value::map([
        (kw::ID, id(n).into()),
        (kw::NAME, format!("File {n}").as_str().into()),
        (key("project-id"), id(PROJECT).into()),
        (key("team-id"), id(TEAM).into()),
        (key("revn"), 7.0.into()),
        (key("vern"), 2.0.into()),
        (key("is-shared"), false.into()),
        (kw::MODIFIED_AT, Value::Date(1_700_000_000_000)),
        (kw::DATA, data),
    ])
}

/// A change of one attribute of a layer.
pub fn set(page: u64, layer: u64, attribute: &str, value: impl Into<Value>) -> Value {
    let operation = Value::map([
        (kw::TYPE, key("set").into()),
        (key("attr"), key(attribute).into()),
        (key("val"), value.into()),
        (key("ignore-touched"), true.into()),
    ]);
    Value::map([
        (kw::TYPE, key("mod-obj").into()),
        (kw::ID, id(layer).into()),
        (kw::PAGE_ID, id(page).into()),
        (key("operations"), Value::vector(vec![operation])),
    ])
}

pub fn remove(page: u64, layer: u64) -> Value {
    Value::map([
        (kw::TYPE, key("del-obj").into()),
        (kw::ID, id(layer).into()),
        (kw::PAGE_ID, id(page).into()),
    ])
}

pub fn add(page: u64, new: u64, parent: u64) -> Value {
    Value::map([
        (kw::TYPE, key("add-obj").into()),
        (kw::ID, id(new).into()),
        (kw::PAGE_ID, id(page).into()),
        (kw::FRAME_ID, id(parent).into()),
        (kw::PARENT_ID, id(parent).into()),
        (kw::OBJ, layer(new, "New", "rect", parent, &[])),
    ])
}

pub fn rename(page: u64, layer: u64, name: &str) -> Value {
    set(page, layer, "name", name)
}
