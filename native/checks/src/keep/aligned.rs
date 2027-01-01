// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Penpot does not write down that a person aligned a text of a copy, so an update gives it the alignment of its component without a word. A text goes back
//! to the one that it had when another copy of the same layer already had the one of now: the component is the same, so a person chose it.

use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::component::in_copy;
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::value::{Shape, Value};
use rustc_hash::FxHashSet;

use crate::design::Design;
use crate::guard::in_order;
use crate::plain::{is_text, paragraphs, text};

/// The alignment of all the paragraphs of a text; nil if it has several.
fn align_of(shape: &Shape) -> Option<String> {
    let of = |align: Value| if align.truthy() { text(&align) } else { "left".to_owned() };
    let all = paragraphs(&shape.get(kw::CONTENT));
    let mut all = all.iter().map(|paragraph| of(paragraph.get(kw::TEXT_ALIGN)));
    let first = all.next()?;
    all.all(|other| other == first).then_some(first)
}

/// The alignments that each layer of a component had in its copies before the update.
#[derive(Debug)]
pub struct Alignments(FxHashSet<(Uuid, Option<String>)>);

fn copied_texts(objects: &Objects) -> impl Iterator<Item = (Uuid, &Shape)> {
    let all = in_order(objects).into_iter().map(|(id, shape)| (id, &**shape));
    all.filter(|(_, shape)| is_text(shape) && in_copy(shape))
}

impl Alignments {
    pub fn of(before: &Design) -> Self {
        let of_page = |objects| copied_texts(objects).filter_map(|(_, shape)| Some((shape.shape_ref()?, align_of(shape))));
        Self(before.pages().iter().flat_map(|page| of_page(page.objects)).collect())
    }

    /// The texts of a page that go back to the alignment that they had.
    pub fn lost(&self, old: &Objects, new: &Objects) -> Vec<(Uuid, String)> {
        let one = |(id, shape): (Uuid, &Shape)| {
            let (was, now) = (align_of(old.get(id)?)?, align_of(shape));
            let chosen = now.as_ref() != Some(&was) && self.0.contains(&(shape.shape_ref()?, now));
            chosen.then_some((id, was))
        };
        copied_texts(new).filter_map(one).collect()
    }
}
