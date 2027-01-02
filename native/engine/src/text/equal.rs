// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `=` of two contents of a text as ClojureScript works it out. It is not the one of `Value` in one thing: a vector is equal to fills
//! with the same things, but those fills are not equal to the vector, so it matters which one is at the left.

use crate::geom::{path_as_written, write_plain_path};
use crate::refused::{Refused, Result};
use crate::value::{Map, Value};

/// `(= a b)`.
pub fn equal(a: &Value, b: &Value) -> Result<bool> {
    match (a, b) {
        (Value::Vector(a) | Value::List(a), Value::Vector(b) | Value::List(b)) => items(a, b),
        // `equiv-sequential` takes anything that is sequential at the right; `-equiv` of `Fills`, only other fills.
        (Value::Vector(a) | Value::List(a), Value::Fills(b)) => items(a, b.to_plain().items().unwrap_or_default()),
        // The same with the lines of a path.
        (Value::Vector(a) | Value::List(a), Value::Path(_)) => items(a, &write_plain_path(&path_as_written(b)?)),
        (Value::Map(a), Value::Map(b)) => maps(a, b),
        (Value::Tagged(tagged), _) | (_, Value::Tagged(tagged)) => Err(Refused::new(format!("a value of the type {} is compared", tagged.0))),
        _ => Ok(a == b),
    }
}

fn items(a: &[Value], b: &[Value]) -> Result<bool> {
    if std::ptr::eq(a, b) {
        return Ok(true);
    }
    if a.len() != b.len() {
        return Ok(false);
    }
    for (a, b) in a.iter().zip(b) {
        if !equal(a, b)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// A `PersistentArrayMap` puts its own values at the left, and `equiv-map`, of a `PersistentHashMap`, at the right.
fn maps(a: &Map, b: &Map) -> Result<bool> {
    if std::ptr::eq(a, b) {
        return Ok(true);
    }
    if a.len() != b.len() {
        return Ok(false);
    }
    for (key, value) in a.iter() {
        let Some(other) = b.find(key) else { return Ok(false) };
        let same = if a.is_hashed() { equal(other, value)? } else { equal(value, other)? };
        if !same {
            return Ok(false);
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::cljs::{Keyword, kw};
    use crate::value::Fills;

    /// The same fills as a list and as `Fills`.
    fn both() -> (Value, Value) {
        let plain = Value::vector(vec![Value::map([(kw::FILL_COLOR, "#0a141e".into()), (kw::FILL_OPACITY, 1.0.into())])]);
        let fills = Fills::from_plain(&plain).unwrap();
        (plain, Value::Fills(Arc::new(fills)))
    }

    #[test]
    fn a_list_is_as_its_fills_but_not_the_other_way() {
        let (plain, fills) = both();
        assert!(equal(&plain, &fills).unwrap());
        assert!(!equal(&fills, &plain).unwrap());
    }

    #[test]
    fn a_big_map_compares_the_other_way() {
        let (plain, fills) = both();
        let node = |value: &Value, more: usize| {
            let others = (0..more).map(|n| (Keyword::new(&format!("other-{n}")), Value::Nil));
            Value::map(others.chain([(kw::FILLS, value.clone())]))
        };
        assert!(equal(&node(&plain, 7), &node(&fills, 7)).unwrap());
        assert!(!equal(&node(&plain, 8), &node(&fills, 8)).unwrap());
        assert!(equal(&node(&fills, 8), &node(&plain, 8)).unwrap());
    }
}
