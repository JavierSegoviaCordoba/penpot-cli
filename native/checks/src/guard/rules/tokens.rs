// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A token that a layer loses.

use penpot_sync_engine::cljs::{Keyword, kw};
use penpot_sync_engine::component::{in_copy, touched_group};
use penpot_sync_engine::value::{Shape, Value};

use crate::guard::pair::Pair;
use crate::guard::{Kind, Problem};
use crate::plain::{brief, has_token, key_order, select, swap_slot, tokens};

const OWN: [Keyword; 4] = [kw::TEXT_CONTENT_TEXT, kw::TEXT_CONTENT_STRUCTURE, kw::NAME_GROUP, kw::VISIBILITY_GROUP];

/// Whether a layer of a copy has something that its component did not give it.
pub fn own_content(shape: &Shape) -> bool {
    swap_slot(shape).is_some() || OWN.iter().any(|group| touched_group(shape, *group))
}

fn gone(pair: &Pair) -> Vec<Keyword> {
    if pair.asked(Kind::Tokens) {
        return Vec::new();
    }
    let was = tokens(pair.was).map(|tokens| key_order(&tokens)).unwrap_or_default();
    was.into_iter()
        .map(|(attribute, _)| attribute)
        .filter(|attribute| !has_token(pair.now, *attribute))
        .collect()
}

fn said(pair: &Pair, lost: &[Keyword]) -> String {
    let was = tokens(pair.was).map_or(Value::Nil, Value::Map);
    format!("loses {}", brief(&select(&was, lost)))
}

/// Of what a person put: all, but what its component does not have any more.
pub fn problem(pair: &Pair) -> Option<Problem> {
    let mut lost = gone(pair);
    if lost.is_empty() || (in_copy(pair.was) && !own_content(pair.was)) {
        return None;
    }
    if let Some(main) = pair.both.write.after.ref_of(pair.both.new, pair.now) {
        lost.retain(|attribute| has_token(&main.shape, *attribute));
    }
    (!lost.is_empty()).then(|| pair.both.say(pair.was, Kind::Tokens, said(pair, &lost)))
}

/// Of a copy with nothing of its own: only what its component still has.
pub fn problem_of_a_copy(pair: &Pair) -> Option<Problem> {
    let mut lost = gone(pair);
    if lost.is_empty() || !in_copy(pair.was) || own_content(pair.was) {
        return None;
    }
    let main = pair.both.write.after.ref_of(pair.both.new, pair.now)?;
    lost.retain(|attribute| has_token(&main.shape, *attribute));
    (!lost.is_empty()).then(|| {
        pair.both
            .say(pair.was, Kind::Tokens, format!("{}, its component has it", said(pair, &lost)))
    })
}
