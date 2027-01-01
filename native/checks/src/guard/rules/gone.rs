// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A layer that goes away.

use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::component::in_copy;
use penpot_sync_engine::model::tree;

use super::tokens::own_content;
use crate::guard::pair::Both;
use crate::guard::{Kind, Problem, in_order};
use crate::plain::{brief, letters};

pub fn problems(both: &Both) -> Vec<Problem> {
    let gone = in_order(both.old).into_iter().filter(|(id, _)| !both.new.contains(*id));
    let mut found = Vec::new();
    for (id, shape) in gone {
        let asked = both.asked(id, Kind::Layers) || shape.parent_id().is_some_and(|parent| both.asked(parent, Kind::Layers));
        if asked || (in_copy(shape) && !own_content(shape)) || in_another_component(both, id) {
            continue;
        }
        let words = letters(shape)
            .map(|words| format!(" {}", brief(&words.as_str().into())))
            .unwrap_or_default();
        let mut problem = both.say(shape, Kind::Layers, format!("the layer goes away{words}"));
        let around = tree::with_parents(both.old, id).filter_map(|shape| Some(shape.get(kw::NAME).as_text()?.to_owned()));
        for name in around {
            if !problem.inside.contains(&name) {
                problem.inside.push(name);
            }
        }
        found.push(problem);
    }
    found
}

/// Whether it is a piece of a component that was changed for another one on purpose.
pub fn in_another_component(both: &Both, id: Uuid) -> bool {
    tree::parent_ids(both.old, id)
        .into_iter()
        .any(|parent| both.asked(parent, Kind::Components))
}
