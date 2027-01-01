// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What somebody changed in a copy, by groups, and the piece that was there before a swap: both are in `:touched`.

use crate::cljs::{Keyword, Uuid, hash, kw};
use crate::value::{Shape, Value};

const SWAP_SLOT: &str = "swap-slot-";
const SMALL_SET_MAX: usize = 8;

fn groups(shape: &Shape) -> Value {
    shape.get(kw::TOUCHED)
}

/// Whether a group is in a `:touched`.
pub fn touched(touched: &Value, group: Keyword) -> bool {
    touched
        .items()
        .is_some_and(|groups| groups.iter().any(|found| found.as_keyword() == Some(group)))
}

/// `touched-group?`.
pub fn touched_group(shape: &Shape, group: Keyword) -> bool {
    touched(&groups(shape), group)
}

/// `set-touched-group`.
pub fn touch(shape: &mut Shape, group: Keyword) {
    let now = groups(shape);
    if touched(&now, group) {
        return;
    }
    let mut items = now.items().unwrap_or_default().to_vec();
    items.push(group.into());
    shape.set(kw::TOUCHED, Value::set(items));
}

/// `get-swap-slot`.
pub fn swap_slot(shape: &Shape) -> Option<Uuid> {
    let touched = groups(shape);
    let groups: Vec<_> = touched.items()?.iter().filter_map(Value::as_keyword).collect();
    // A small set is walked as it came, and a bigger one by hash.
    let hashed = groups.len() > SMALL_SET_MAX;
    let mut slots = groups.into_iter().filter(|group| group.name().starts_with(SWAP_SLOT));
    let slot = match hashed {
        true => slots.min_by_key(|group| hash::walk_order(group.hash_code()))?,
        false => slots.next()?,
    };
    Uuid::parse(&slot.name()[SWAP_SLOT.len()..])
}

/// `normal-touched-groups`: the ones that are not a swap.
pub fn normal_touched_groups(shape: &Shape) -> Vec<Keyword> {
    let touched = groups(shape);
    let groups = touched.items().unwrap_or_default().iter().filter_map(Value::as_keyword);
    groups.filter(|group| !group.name().starts_with(SWAP_SLOT)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_group_and_a_swap() {
        let slot = Keyword::new("swap-slot-00000000-0000-8000-8000-000000000007");
        let mut shape = Shape::default();
        assert!(!touched_group(&shape, kw::FILL_GROUP));
        touch(&mut shape, kw::FILL_GROUP);
        touch(&mut shape, kw::FILL_GROUP);
        assert_eq!(swap_slot(&shape), None);
        touch(&mut shape, slot);
        assert!(touched_group(&shape, kw::FILL_GROUP));
        assert_eq!(swap_slot(&shape), Uuid::parse("00000000-0000-8000-8000-000000000007"));
        assert_eq!(normal_touched_groups(&shape), [kw::FILL_GROUP]);
        for other in 1..=6 {
            touch(&mut shape, Keyword::new(&format!("swap-slot-00000000-0000-8000-8000-00000000001{other}")));
            assert_eq!(swap_slot(&shape), Uuid::parse("00000000-0000-8000-8000-000000000007"));
        }
    }
}
