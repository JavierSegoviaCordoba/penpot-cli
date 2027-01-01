// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Another component in the same place: the words written by hand that were seen must still be there.

use penpot_sync_engine::cljs::kw;
use penpot_sync_engine::component::touched_group;
use penpot_sync_engine::model::tree;

use super::gone::in_another_component;
use crate::guard::pair::Both;
use crate::guard::{Kind, Problem, in_order};
use crate::plain::{brief, letters, unseen};

pub fn problems(both: &Both) -> Vec<Problem> {
    let mut found = Vec::new();
    for (id, shape) in in_order(both.old) {
        let by_hand = touched_group(shape, kw::TEXT_CONTENT_TEXT) || touched_group(shape, kw::TEXT_CONTENT_STRUCTURE);
        if both.new.contains(id) || !by_hand || unseen(both.old, id) {
            continue;
        }
        let Some(words) = letters(shape).filter(|words| !words.is_empty()) else {
            continue;
        };
        if !in_another_component(both, id) {
            continue;
        }
        let near = tree::parent_ids(both.old, id).into_iter().find(|parent| both.new.contains(*parent));
        let inside = near.map(|near| tree::with_children_ids(both.new, near)).unwrap_or_default();
        let there = |words: &str| inside.iter().filter_map(|id| letters(both.new.get(*id)?)).any(|now| now == words);
        if !there(&words) {
            let mut problem = both.say(
                shape,
                Kind::Content,
                format!("its words go with the new component: {}", brief(&words.as_str().into())),
            );
            problem.gone = Some(words);
            found.push(problem);
        }
    }
    found
}
