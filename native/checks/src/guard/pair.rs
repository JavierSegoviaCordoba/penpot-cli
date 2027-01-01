// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What a rule looks at: a page as it was and as it would be, or a layer of it.

use std::sync::Arc;

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::component::{in_copy, touched_group};
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::value::{Shape, Value};

use super::{Kind, Problem, Write};
use crate::design::Design;

pub struct Both<'w, 'a> {
    pub write: &'w Write<'a>,
    /// The file with this page as it was.
    pub was: &'w Design<'a>,
    pub page: &'w Value,
    pub old: &'a Objects,
    pub new: &'a Objects,
}

impl Both<'_, '_> {
    pub fn asked(&self, layer: Uuid, kind: Kind) -> bool {
        self.write.asked.has(layer, kind)
    }

    pub fn say(&self, shape: &Shape, kind: Kind, what: impl Into<String>) -> Problem {
        Problem {
            kind,
            layer: shape.id(),
            page: self.page.clone(),
            name: shape.get(kw::NAME),
            what: what.into(),
            inside: Vec::new(),
            gone: None,
        }
    }
}

pub struct Pair<'w, 'a> {
    pub both: &'w Both<'w, 'a>,
    pub id: Uuid,
    pub was: &'a Arc<Shape>,
    pub now: &'a Arc<Shape>,
}

impl<'a> Pair<'_, 'a> {
    pub fn asked(&self, kind: Kind) -> bool {
        self.both.asked(self.id, kind)
    }

    /// Whether it is not of a copy, or one of these things was or is written in the copy itself, and not taken from its component.
    pub fn by_hand(&self, groups: &[Keyword]) -> bool {
        !in_copy(self.was)
            || groups
                .iter()
                .any(|group| touched_group(self.was, *group) || touched_group(self.now, *group))
    }

    pub fn old_parent(&self) -> Option<&'a Arc<Shape>> {
        self.both.old.get(self.was.parent_id()?)
    }

    pub fn new_parent(&self) -> Option<&'a Arc<Shape>> {
        self.both.new.get(self.now.parent_id()?)
    }
}
