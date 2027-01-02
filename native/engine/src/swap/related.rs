// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The group that says which piece was in a place before a swap.

use crate::cljs::{Keyword, Uuid, kw};
use crate::component::normal_touched_groups;
use crate::value::{Shape, Value};

const PREFIX: &str = "swap-slot-";

/// `build-swap-slot-group`
pub fn swap_slot_group(slot: Uuid) -> Keyword {
    Keyword::new(&format!("{PREFIX}{slot}"))
}

/// `swap-slot?`
pub fn is_swap_slot(group: Keyword) -> bool {
    group.name().starts_with(PREFIX)
}

/// `remove-swap-slot` and `set-swap-slot`.
pub fn change_slot(shape: &mut Shape, slot: Uuid) {
    let mut groups = normal_touched_groups(shape);
    groups.push(swap_slot_group(slot));
    shape.set(kw::TOUCHED, Value::set(groups.into_iter().map(Value::from).collect()));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::component::{swap_slot, touch, touched_group};

    #[test]
    fn a_layer_has_one_slot() {
        let mut shape = Shape::default();
        touch(&mut shape, kw::FILL_GROUP);
        touch(&mut shape, swap_slot_group(Uuid::numbered(1)));
        change_slot(&mut shape, Uuid::numbered(2));
        assert_eq!(swap_slot(&shape), Some(Uuid::numbered(2)));
        assert!(touched_group(&shape, kw::FILL_GROUP));
        assert_eq!(shape.get(kw::TOUCHED).items().unwrap().len(), 2);
    }
}
