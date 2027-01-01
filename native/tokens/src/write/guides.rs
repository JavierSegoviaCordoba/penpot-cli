// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The guides of a board go with it: `move-frame-guides` of frontend/src/app/main/data/workspace/guides.cljs. Penpot only does it in the page that is open.

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::geom::Tree;
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::refused::{Refused, Result};
use penpot_sync_engine::value::{Shape, Value};

#[derive(Clone, Debug)]
pub struct Guide {
    id: Uuid,
    board: Uuid,
    axis: Keyword,
    before: f64,
    position: f64,
}

impl Guide {
    pub fn is_in(&self, objects: &Objects) -> bool {
        objects.get(self.board).is_some()
    }
}

/// The guides of a page that are of a board.
pub fn read(page: &Value) -> Result<Vec<Guide>> {
    let guides = page.get(Keyword::new("guides"));
    let mut found = Vec::new();
    for (_, guide) in guides.as_map().into_iter().flat_map(|guides| guides.iter()) {
        let Some(board) = guide.get(kw::FRAME_ID).as_uuid() else { continue };
        let position = guide.get(Keyword::new("position")).as_number();
        let parts = (guide.get(kw::ID).as_uuid(), guide.get(Keyword::new("axis")).as_keyword(), position);
        let (Some(id), Some(axis), Some(position)) = parts else {
            return Err(Refused::new("a guide is not written as Penpot does"));
        };
        found.push(Guide {
            id,
            board,
            axis,
            before: position,
            position,
        });
    }
    Ok(found)
}

/// `before` are the layers of the page before the tokens, also for what moves a board a second time.
pub fn follow(guides: &mut [Guide], before: &Objects, tree: &Tree) -> Result<()> {
    for guide in guides {
        let (Some(modifiers), Some(board)) = (tree.get(&guide.board), before.get(guide.board)) else {
            continue;
        };
        if board.kind() != Some(kw::FRAME) {
            continue;
        }
        let mut moved = board.as_ref().clone();
        modifiers.apply(&mut moved)?;
        let place = |shape: &Shape| shape.get(guide.axis).as_number();
        if let (Some(from), Some(to)) = (place(board), place(&moved)) {
            guide.position += to - from;
        }
    }
    Ok(())
}

/// The ones that are in another place, and the place.
pub fn moved(guides: &[Guide]) -> Vec<(Uuid, f64)> {
    let moved = guides.iter().filter(|guide| guide.position != guide.before);
    moved.map(|guide| (guide.id, guide.position)).collect()
}
