// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The guides of a board go with it: `move-frame-guides` of frontend/src/app/main/data/workspace/guides.cljs. Penpot only does it in the page that is open:
//! see `differences`.

use std::sync::Arc;

use anyhow::{Context, Result};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::value::{Shape, Value};

fn guides_key() -> Keyword {
    Keyword::new("guides")
}

fn position() -> Keyword {
    Keyword::new("position")
}

/// The ones of a page.
#[derive(Clone, Debug, Default)]
pub struct Guides {
    all: Vec<Guide>,
}

#[derive(Clone, Debug)]
struct Guide {
    id: Uuid,
    board: Uuid,
    axis: Keyword,
    before: f64,
    position: f64,
}

impl Guides {
    /// The ones of a page that are of a board. The others are of nobody, and stay.
    pub fn of(page: &Value) -> Result<Self> {
        let guides = page.get(guides_key());
        let guides = guides.as_map().into_iter().flat_map(|guides| guides.iter());
        let of_a_board = guides.filter(|(_, guide)| guide.get(kw::FRAME_ID).as_uuid().is_some());
        let all = of_a_board.map(|(id, guide)| {
            let position = guide.get(position()).as_number()?;
            Some(Guide {
                id: id.as_uuid()?,
                board: guide.get(kw::FRAME_ID).as_uuid()?,
                axis: guide.get(Keyword::new("axis")).as_keyword()?,
                before: position,
                position,
            })
        });
        let all = all.collect::<Option<_>>().context("a guide is not written as Penpot does")?;
        Ok(Self { all })
    }

    /// A layer moves. `before` and `after`: it, in this page.
    pub fn follow(&mut self, before: &Shape, after: &Shape) {
        if before.kind() != Some(kw::FRAME) {
            return;
        }
        for guide in self.all.iter_mut().filter(|guide| guide.board == before.id()) {
            let place = |board: &Shape| board.get(guide.axis).as_number();
            if let (Some(from), Some(to)) = (place(before), place(after)) {
                guide.position += to - from;
            }
        }
    }

    /// The places that something else worked out.
    pub fn put(&mut self, places: &[(Uuid, f64)]) {
        for (id, position) in places {
            let guide = self.all.iter_mut().find(|guide| guide.id == *id);
            guide.into_iter().for_each(|guide| guide.position = *position);
        }
    }

    /// Whether a board has some.
    pub fn has(&self, board: Uuid) -> bool {
        self.all.iter().any(|guide| guide.board == board)
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    pub fn moved(&self) -> bool {
        self.all.iter().any(Guide::moved)
    }

    /// The ones that moved, whole. `page`: as it was.
    pub fn now(&self, page: &Value) -> Vec<(Uuid, Value)> {
        let guides = page.get(guides_key());
        let now = |guide: &Guide| {
            let Value::Map(mut whole) = guides.as_map()?.get(guide.id).clone() else {
                return None;
            };
            Arc::make_mut(&mut whole).set(position(), guide.position);
            Some((guide.id, Value::Map(whole)))
        };
        self.all.iter().filter(|guide| guide.moved()).filter_map(now).collect()
    }
}

impl Guide {
    fn moved(&self) -> bool {
        self.before != self.position
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board(id: Uuid, x: f64) -> Shape {
        let attributes = [
            (kw::ID, Value::from(id)),
            (kw::TYPE, kw::FRAME.into()),
            (kw::X, x.into()),
            (kw::Y, 5.0.into()),
        ];
        attributes.into_iter().collect()
    }

    #[test]
    fn a_guide_goes_with_its_board_and_only_with_it() {
        let [one, other, own, free] = [1, 2, 3, 4].map(Uuid::numbered);
        let guide = |id: Uuid, axis: &str, board: Option<Uuid>| {
            let guide = Value::map([
                (kw::ID, Value::from(id)),
                (Keyword::new("axis"), Keyword::new(axis).into()),
                (position(), 100.0.into()),
                (kw::FRAME_ID, board.into()),
            ]);
            (Value::from(id), guide)
        };
        let guides = [guide(own, "x", Some(one)), guide(free, "x", None)];
        let page = Value::map([(guides_key(), Value::Map(Arc::new(guides.into_iter().collect())))]);
        let mut guides = Guides::of(&page).unwrap();
        guides.follow(&board(other, 0.0), &board(other, 50.0));
        assert!(!guides.moved());
        guides.follow(&board(one, 0.0), &board(one, 50.0));
        guides.follow(&board(one, 50.0), &board(one, 40.0));
        let now = guides.now(&page);
        assert_eq!(now.len(), 1);
        assert_eq!(now[0].0, own);
        assert_eq!(now[0].1.get(position()).as_number(), Some(140.0));
        assert_eq!(now[0].1.get(kw::FRAME_ID).as_uuid(), Some(one));
    }
}
