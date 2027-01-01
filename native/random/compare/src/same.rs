// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Whether an answer is the one of Penpot: the same types, the same values and the same order of the keys.

use penpot_sync_engine::value::Value;

/// `expected` is read from what Penpot wrote, so its keys came in the order in which Penpot walks them.
pub fn same(ours: &Value, expected: &Value) -> bool {
    match (ours, expected) {
        (Value::Map(a), Value::Map(b)) => {
            let walked = a.walk().expect("keys with a known hash");
            a.len() == b.len() && walked.iter().zip(b.iter()).all(|((k1, v1), (k2, v2))| k1 == k2 && same(v1, v2))
        }
        (Value::Vector(a), Value::Vector(b)) | (Value::List(a), Value::List(b)) => {
            a.len() == b.len() && a.iter().zip(b.iter()).all(|(a, b)| same(a, b))
        }
        // The bytes of some opacities are not the same after writing and reading them.
        (Value::Fills(a), Value::Fills(b)) => same(&a.to_plain(), &b.to_plain()),
        (Value::Number(a), Value::Number(b)) => a == b || (a.is_nan() && b.is_nan()),
        (a, b) => a == b,
    }
}
