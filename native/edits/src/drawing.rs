// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! New boards, rectangles, ellipses and texts: `setup-shape` of Penpot, and the operations that draw them.

use std::sync::Arc;

use anyhow::{Result, ensure};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw, next_id};
use penpot_sync_engine::model::{Action, Change};
use penpot_sync_engine::value::{Matrix, Point, Rect, Shape, Value};

use crate::asked::{New, Place, Set};
use crate::commit::By;
use crate::gridding::Where;
use crate::lettering::content;
use crate::operation::{Plain, Text};
use crate::painting::paint;
use crate::properties::key;
use crate::session::Session;
use crate::watch::Watch;

const SIDE: f64 = 100.0;

/// `setup-rect`, in the corner of the page.
pub fn new_layer(id: Uuid, kind: Keyword, side: f64) -> Shape {
    let mut shape = Shape::default();
    let corners = [(0.0, 0.0), (side, 0.0), (side, side), (0.0, side)];
    shape.set(kw::ID, id);
    shape.set(kw::TYPE, kind);
    shape.set(kw::PARENT_ID, Uuid::ZERO);
    shape.set(kw::FRAME_ID, Uuid::ZERO);
    for (key, value) in [(kw::X, 0.0), (kw::Y, 0.0), (kw::WIDTH, side), (kw::HEIGHT, side), (kw::ROTATION, 0.0)] {
        shape.set(key, value);
    }
    shape.set(kw::SELRECT, Rect::make(0.0, 0.0, side, side));
    shape.set(kw::POINTS, Value::vector(corners.map(|(x, y)| Point { x, y }.into()).to_vec()));
    shape.set(kw::TRANSFORM, Matrix::UNIT);
    shape.set(kw::TRANSFORM_INVERSE, Matrix::UNIT);
    shape
}

fn new_text(id: Uuid, words: &str) -> Shape {
    let mut shape = new_layer(id, kw::TEXT, 1.0);
    shape.set(kw::NAME, "Text");
    shape.set(kw::GROW_TYPE, Keyword::new("auto-width"));
    shape.set(kw::CONTENT, content(words));
    shape
}

/// `minimal-frame-attrs`, `minimal-rect-attrs` and `minimal-circle-attrs`.
fn new_box(id: Uuid, kind: Keyword) -> Shape {
    let (name, color) = match kind {
        kw::FRAME => ("Board", "#FFFFFF"),
        kind if kind.name() == "rect" => ("Rectangle", "#B1B2B5"),
        _ => ("Ellipse", "#B1B2B5"),
    };
    let mut shape = new_layer(id, kind, SIDE);
    shape.set(kw::NAME, name);
    shape.set(kw::FILLS, Value::vector(vec![paint(color)]));
    shape.set(kw::STROKES, Value::vector(Vec::new()));
    if kind.name() != "circle" {
        ["r1", "r2", "r3", "r4"].map(key).iter().for_each(|corner| shape.set(*corner, 0.0));
    }
    if kind == kw::FRAME {
        shape.set(kw::SHAPES, Value::vector(Vec::new()));
        shape.set(key("hide-fill-on-export"), false);
    }
    shape.set(kw::PROPORTION, 1.0);
    shape.set(kw::PROPORTION_LOCK, false);
    shape
}

/// An empty board with a size and a place.
pub fn board_of_size(id: Uuid, size: Rect) -> Shape {
    let mut board = new_box(id, kw::FRAME);
    let corners = [
        (size.x, size.y),
        (size.x + size.width, size.y),
        (size.x + size.width, size.y + size.height),
        (size.x, size.y + size.height),
    ];
    for (key, value) in [(kw::X, size.x), (kw::Y, size.y), (kw::WIDTH, size.width), (kw::HEIGHT, size.height)] {
        board.set(key, value);
    }
    board.set(kw::SELRECT, size);
    board.set(kw::POINTS, Value::vector(corners.map(|(x, y)| Point { x, y }.into()).to_vec()));
    board
}

impl<W: Watch> Session<'_, W> {
    pub(crate) fn draw(&mut self, kind: Keyword, new: &New<Plain>) -> Result<()> {
        self.open_place(&new.place)?;
        let id = next_id();
        self.add(vec![new_box(id, kind).into()], false)?;
        self.place(id, &new.place, &new.set)
    }

    pub(crate) fn text(&mut self, new: &New<Text>) -> Result<()> {
        ensure!(!new.own.text.is_empty(), "a new text needs its words");
        self.open_place(&new.place)?;
        let id = next_id();
        self.add(vec![new_text(id, &new.own.text).into()], false)?;
        self.rewritten.push(id);
        self.measure_later(&[id], None, false);
        self.place(id, &new.place, &new.set)
    }

    /// `add-object` of some layers, each one before the ones inside of it.
    pub(crate) fn add(&mut self, layers: Vec<Arc<Shape>>, ignore_touched: bool) -> Result<()> {
        let container = self.here();
        let changes: Vec<Change> = layers
            .into_iter()
            .map(|shape| Action::Add {
                id: shape.id(),
                parent_id: shape.parent_id(),
                frame_id: shape.frame_id(),
                index: None,
                ignore_touched,
                shape,
            })
            .map(|action| Change { container, action })
            .collect();
        let group = self.history.new_group();
        self.commit_changes(By::Edit, group, &changes)
    }

    /// `where` of the program: the page where a new layer goes.
    pub(crate) fn open_place(&mut self, place: &Place) -> Result<()> {
        match &place.to {
            Some(to) if to != "page" => self.layer(to).map(drop),
            _ => self.page(place.page.as_deref()),
        }
    }

    /// `place` of the program: the name of a new layer for the next operations, its board and its values.
    pub(crate) fn place(&mut self, id: Uuid, place: &Place, set: &Set) -> Result<()> {
        if let Some(name) = &place.as_name {
            self.names.insert(name.clone(), id);
        }
        if let Some(to) = place.to.as_ref().filter(|to| *to != "page") {
            let board = self.layer(to)?;
            self.put_in(id, board, Where::new(place.index, place.row, place.column)?)?;
        }
        if set.says_nothing() {
            return Ok(());
        }
        self.set_layer(id, set)
    }
}
