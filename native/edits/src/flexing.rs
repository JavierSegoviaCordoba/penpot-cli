// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A board that starts to lay out what it has inside: the operation `layout`, with `create-layout-from-id` of the page.

use anyhow::{Context, Result, bail, ensure};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::component::has_any_layout;
use penpot_sync_engine::value::{Shape, Value};
use serde_json::{Map, Value as Json};

use crate::gridding::start_grid;
use crate::properties::key;
use crate::session::Session;
use crate::watch::Watch;

/// `initial-flex-layout`, without its numbers.
const FIRST: [(&str, &str); 8] = [
    ("layout", "flex"),
    ("layout-flex-dir", "row"),
    ("layout-gap-type", "multiple"),
    ("layout-align-items", "start"),
    ("layout-justify-content", "start"),
    ("layout-align-content", "stretch"),
    ("layout-wrap-type", "nowrap"),
    ("layout-padding-type", "simple"),
];

fn zeros(names: &[&str]) -> Value {
    let mut map = penpot_sync_engine::value::Map::default();
    names.iter().for_each(|name| map.set(key(name), 0.0));
    Value::Map(map.into())
}

impl<W: Watch> Session<'_, W> {
    pub(crate) fn add_layout(&mut self, id: &str, kind: &str, layout: Option<&Map<String, Json>>) -> Result<()> {
        let id = self.layer(id)?;
        let layer = self.open.now().get(id).context("the layer is not there")?.clone();
        ensure!(layer.kind() == Some(kw::FRAME), "only a board can have a layout");
        ensure!(!has_any_layout(&layer), "the board has a layout already");
        match kind {
            "flex" | "grid" => {}
            _ => bail!("type is flex or grid"),
        }
        self.together(|session| session.start_layout(id, kind, layer.children(), |_| {}))?;
        self.lay_out_later(None, vec![id]);
        self.settle()?;
        match layout {
            Some(layout) => self.arrange(id, layout),
            None => Ok(()),
        }
    }

    /// `create-layout-from-id`. `first`: what the board has besides what every flex starts with.
    pub(crate) fn start_layout(&mut self, id: Uuid, kind: &str, children: &[Uuid], first: impl Fn(&mut Shape)) -> Result<()> {
        self.update(&[id], &[], |board, objects| {
            if kind == "grid" {
                return start_grid(board, objects);
            }
            FIRST.iter().for_each(|(name, value)| board.set(key(name), Keyword::new(value)));
            board.set(key("layout-gap"), zeros(&["row-gap", "column-gap"]));
            board.set(kw::LAYOUT_PADDING, zeros(&["p1", "p2", "p3", "p4"]));
            first(board);
            Ok(())
        })?;
        self.update(children, &[], |child, _| {
            ["constraints-h", "constraints-v"].iter().for_each(|side| child.remove(key(side)));
            Ok(())
        })
    }
}
