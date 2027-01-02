// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Lines that somebody writes as a text: the operation `path`, with `createPath` and `d` of the plugins.

use anyhow::{Context, Result, ensure};
use penpot_sync_engine::cljs::{Uuid, kw, next_id};
use penpot_sync_engine::geom::set_points;
use penpot_sync_engine::path::{Segment, extent, read, write};
use penpot_sync_engine::value::{Point, Shape, Value};
use serde::de::Error;
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value as Json};

use crate::asked::{New, Own};
use crate::drawing::new_layer;
use crate::properties::key;
use crate::session::Session;
use crate::svg::lines;
use crate::watch::Watch;

/// A new path, or other lines for one that is there.
#[derive(Clone, Debug)]
pub enum Path {
    New(Box<New<Lines>>),
    Again(Again),
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Again {
    pub id: String,
    d: String,
}

impl<'de> Deserialize<'de> for Path {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let all = Json::Object(Map::deserialize(from)?);
        let path = if all.get("id").is_some() {
            serde_json::from_value(all).map(Self::Again)
        } else {
            serde_json::from_value(all).map(Self::New)
        };
        path.map_err(D::Error::custom)
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Lines {
    pub d: String,
}

impl Own for Lines {
    const KEYS: &[&str] = &["d"];
}

/// The line that Penpot paints in a new path.
fn stroke() -> Value {
    Value::map([
        (key("stroke-style"), key("solid").into()),
        (key("stroke-alignment"), key("center").into()),
        (key("stroke-width"), 1.0.into()),
        (key("stroke-color"), "#000000".into()),
        (key("stroke-opacity"), 1.0.into()),
    ])
}

/// The lines of a layer, and its size, which is the one of them.
fn draw(layer: &mut Shape, lines: &[Segment]) -> Result<()> {
    let content = write(lines);
    let size = extent(&read(&content)?).context("the lines of d have no size")?;
    layer.set(kw::CONTENT, content);
    layer.set(kw::SELRECT, size);
    set_points(
        layer,
        [(size.x1, size.y1), (size.x2, size.y1), (size.x2, size.y2), (size.x1, size.y2)].map(|(x, y)| Point::new(x, y)),
    );
    Ok(())
}

fn new_path(id: Uuid) -> Result<Shape> {
    let mut path = new_layer(id, kw::PATH, 0.0);
    for name in [kw::X, kw::Y, kw::WIDTH, kw::HEIGHT] {
        path.remove(name);
    }
    path.set(kw::NAME, "Path");
    path.set(kw::FILLS, Value::vector(Vec::new()));
    path.set(kw::STROKES, Value::vector(vec![stroke()]));
    path.set(kw::PROPORTION, 1.0);
    path.set(kw::PROPORTION_LOCK, false);
    draw(
        &mut path,
        &[Segment::start(Point::new(0.0, 0.0)), Segment::line(Point::new(100.0, 100.0))],
    )?;
    Ok(path)
}

impl<W: Watch> Session<'_, W> {
    pub(crate) fn path(&mut self, path: &Path) -> Result<()> {
        match path {
            Path::New(new) => self.new_path(new),
            Path::Again(again) => self.draw_again(again),
        }
    }

    fn new_path(&mut self, new: &New<Lines>) -> Result<()> {
        let lines = lines(&new.own.d)?;
        self.open_place(&new.place)?;
        let id = next_id();
        self.add(vec![new_path(id)?.into()], false)?;
        self.draw_lines(id, &lines)?;
        self.place(id, &new.place, &new.set)
    }

    fn draw_again(&mut self, again: &Again) -> Result<()> {
        let id = self.layer(&again.id)?;
        let is_path = self.open.now().get(id).is_some_and(|layer| layer.kind() == Some(kw::PATH));
        ensure!(is_path, "only a path has a d");
        self.draw_lines(id, &lines(&again.d)?)
    }

    fn draw_lines(&mut self, id: Uuid, lines: &[Segment]) -> Result<()> {
        self.update(&[id], &[], |layer, _| draw(layer, lines))
    }
}
