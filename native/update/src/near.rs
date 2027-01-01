// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Equal but for the last decimals, and for empty against missing: `same?` of `penpot-cli.history`.

use penpot_sync_engine::cljs::Keyword;
use penpot_sync_engine::value::{Map, Value};

/// The bytes of a piece of a drawing, which start with the kind of piece.
const SEGMENT: usize = 28;
const KIND: usize = 4;

pub fn same(one: &Value, other: &Value, far: f64) -> bool {
    let near = |one: &[f64], other: &[f64]| {
        let mut pairs = one.iter().zip(other);
        pairs.all(|(one, other)| (one - other).abs() < far)
    };
    match (one, other) {
        (Value::Number(one), Value::Number(other)) => near(&[*one], &[*other]),
        (Value::Nil, Value::Nil) => true,
        (Value::Nil, value) | (value, Value::Nil) => is_nothing(value),
        (Value::Point(one), Value::Point(other)) => near(&[one.x, one.y], &[other.x, other.y]),
        (Value::Rect(one), Value::Rect(other)) => near(&one.numbers(), &other.numbers()),
        (Value::Matrix(a), Value::Matrix(b)) => near(&[a.a, a.b, a.c, a.d, a.e, a.f], &[b.a, b.b, b.c, b.d, b.e, b.f]),
        (Value::Path(one), Value::Path(other)) => same_drawing(one, other, far),
        (Value::Map(one), Value::Map(other)) => has_same(one, other, far) && has_same(other, one, far),
        (one, other) => match (row(one), row(other)) {
            (Some(one), Some(other)) => one.len() == other.len() && one.iter().zip(other).all(|(one, other)| same(one, other, far)),
            _ => one == other,
        },
    }
}

fn row(value: &Value) -> Option<&[Value]> {
    match value {
        Value::Vector(items) | Value::List(items) => Some(items),
        _ => None,
    }
}

fn is_nothing(value: &Value) -> bool {
    match value {
        Value::Bool(value) => !value,
        Value::Map(map) => map.is_empty(),
        Value::Vector(items) | Value::List(items) | Value::Set(items) => items.is_empty(),
        _ => false,
    }
}

fn has_same(one: &Map, other: &Map, far: f64) -> bool {
    let written = Value::from(Keyword::new("modified-at"));
    one.iter().filter(|(key, _)| *key != written).all(|(key, value)| {
        let other = other.find(key).unwrap_or(&Value::Nil);
        same(value, other, far)
    })
}

/// Its points, not its bytes.
fn same_drawing(one: &[u8], other: &[u8], far: f64) -> bool {
    let number = |bytes: &[u8; 4]| f64::from(f32::from_le_bytes(*bytes));
    let same_piece = |(one, other): (&[u8; SEGMENT], &[u8; SEGMENT])| {
        let mut numbers = one[KIND..].as_chunks().0.iter().zip(other[KIND..].as_chunks().0);
        one[..KIND] == other[..KIND] && numbers.all(|(one, other)| (number(one) - number(other)).abs() < far)
    };
    one.len() == other.len() && one.as_chunks().0.iter().zip(other.as_chunks().0).all(same_piece)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_decimals_do_not_count() {
        let list = |number: f64| Value::vector(vec![number.into()]);
        assert!(same(&list(1.0), &list(1.0005), 0.001));
        assert!(!same(&list(1.0), &list(1.002), 0.001));
    }

    #[test]
    fn empty_is_as_missing() {
        assert!(same(&Value::Nil, &Value::vector(vec![]), 0.001));
        assert!(same(&false.into(), &Value::Nil, 0.001));
        assert!(!same(&0.0.into(), &Value::Nil, 0.001));
    }

    #[test]
    fn a_date_of_change_does_not_count() {
        let map = |at: f64, x: f64| Value::map([(Keyword::new("modified-at"), at.into()), (Keyword::new("x"), x.into())]);
        assert!(same(&map(1.0, 2.0), &map(5.0, 2.0), 0.001));
        assert!(!same(&map(1.0, 2.0), &map(1.0, 3.0), 0.001));
    }
}
