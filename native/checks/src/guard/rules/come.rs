// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A layer that is new and is not a piece of a copy.

use penpot_sync_engine::component::in_copy;

use crate::guard::pair::Both;
use crate::guard::{Kind, Problem, in_order};

pub fn problems(both: &Both) -> Vec<Problem> {
    let new = in_order(both.new).into_iter().filter(|(id, _)| !both.old.contains(*id));
    let odd = new.filter(|(id, shape)| !in_copy(shape) && !both.asked(*id, Kind::Layers));
    odd.map(|(_, shape)| both.say(shape, Kind::Layers, "a new layer that nobody asked for"))
        .collect()
}
