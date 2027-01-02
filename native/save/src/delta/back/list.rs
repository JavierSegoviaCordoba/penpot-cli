// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The children of a layer, or any list with an order, after going back.

use penpot_sync_engine::value::Value;

/// As it was before, with what somebody else added and without what they took away. `None` when both ordered it differently.
pub fn back(before: &[Value], after: &[Value], now: &[Value]) -> Option<Vec<Value>> {
    let common = |list: &[Value], other: &[Value]| list.iter().filter(|id| other.contains(id)).cloned().collect::<Vec<_>>();
    if common(after, now) != common(now, after) {
        return None;
    }
    let taken = |id: &Value| after.contains(id) && !now.contains(id);
    let mut list: Vec<Value> = before.iter().filter(|id| !taken(id)).cloned().collect();
    for (at, id) in now.iter().enumerate() {
        if after.contains(id) || before.contains(id) || list.contains(id) {
            continue;
        }
        let place = match at.checked_sub(1).map(|at| &now[at]) {
            None => 0,
            Some(left) => list.iter().position(|known| known == left).map_or(list.len(), |place| place + 1),
        };
        list.insert(place, id.clone());
    }
    Some(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(numbers: &[i32]) -> Vec<Value> {
        numbers.iter().map(|number| f64::from(*number).into()).collect()
    }

    #[test]
    fn what_others_added_stays_beside_what_it_had_before() {
        let found = back(&list(&[1, 2, 3]), &list(&[1, 3]), &list(&[1, 9, 3]));
        assert_eq!(found, Some(list(&[1, 9, 2, 3])));
        assert_eq!(back(&list(&[1]), &list(&[1, 2]), &list(&[8, 1, 2, 9])), Some(list(&[8, 1, 9])));
    }

    #[test]
    fn what_others_took_away_does_not_come_back() {
        assert_eq!(back(&list(&[2, 1, 3]), &list(&[1, 2, 3]), &list(&[1, 3])), Some(list(&[1, 3])));
    }

    #[test]
    fn two_orders_are_a_conflict() {
        assert_eq!(back(&list(&[1, 2]), &list(&[2, 1]), &list(&[1, 2])), None);
    }
}
