// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What a copy may have of its own: it is only counted.

use penpot_sync_engine::cljs::{Keyword, kw};
use penpot_sync_engine::value::Shape;

use crate::plain::{letters, swap_slot};

/// `main`: the layer whose place it has.
pub fn kinds(shape: &Shape, main: Option<&Shape>) -> Vec<Keyword> {
    let differs = |is: fn(&Shape, &Shape) -> bool| main.is_some_and(|main| is(shape, main));
    let all = [
        ("pieces", swap_slot(shape).is_some()),
        ("texts", differs(|shape, main| letters(shape) != letters(main))),
        ("hidden", differs(|shape, main| shape.has(kw::HIDDEN) != main.has(kw::HIDDEN))),
        ("names", differs(|shape, main| shape.get(kw::NAME) != main.get(kw::NAME))),
        ("links", shape.get(kw::INTERACTIONS).items().is_some_and(|links| !links.is_empty())),
    ];
    all.into_iter().filter(|(_, has)| *has).map(|(name, _)| Keyword::new(name)).collect()
}
