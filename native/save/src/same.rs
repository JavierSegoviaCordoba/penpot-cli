// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! When two values are the same one: `same?` and `as-saved?` of `penpot-cli.history`.

use std::sync::Arc;

use penpot_sync_engine::cljs::{Keyword, kw};
use penpot_sync_engine::value::{Map, Value};

/// How far two numbers can be and still be the same one, when the last decimals do not count.
pub const FAR: f64 = 0.001;
/// Every number has to be the same one, and only empty against missing does not count.
pub const EXACT: f64 = 0.0;

/// The bytes of a piece of a drawing, which start with the kind of piece.
const SEGMENT: usize = 28;
const KIND: usize = 4;

/// Equal but for numbers nearer than `far`, for empty against missing, and for the dates.
pub fn same(one: &Value, other: &Value, far: f64) -> bool {
    match (one, other) {
        (Value::Number(one), Value::Number(other)) => near(*one, *other, far),
        (Value::Nil, Value::Nil) => true,
        (Value::Nil, value) | (value, Value::Nil) => is_nothing(value),
        (Value::Map(one), Value::Map(other)) => Arc::ptr_eq(one, other) || (has_same(one, other, far) && has_same(other, one, far)),
        (Value::Shape(one), Value::Shape(other)) if Arc::ptr_eq(one, other) => true,
        (Value::Path(one), Value::Path(other)) => one == other || same_drawing(one, other, far),
        // The order counts inside: in the sets and the themes of the tokens the last one wins.
        (Value::Tagged(one), Value::Tagged(other)) => one.0 == other.0 && same(&one.1, &other.1, far),
        (one, other) => match (row(one), row(other), keyed(one), keyed(other)) {
            (Some(one), Some(other), ..) => one.len() == other.len() && one.iter().zip(other).all(|(one, other)| same(one, other, far)),
            (.., Some(one), Some(other)) => has_same(&one, &other, far) && has_same(&other, &one, far),
            _ => one == other,
        },
    }
}

/// Whether what the server has is what was sent. A picture that comes from another file is copied by the server into the file, with an id of its own.
pub fn as_saved(one: &Value, other: &Value, far: f64) -> bool {
    same(one, other, far) || same(&pictures_by_look(one), &pictures_by_look(other), far)
}

fn near(one: f64, other: f64, far: f64) -> bool {
    one == other || (one - other).abs() < far
}

fn row(value: &Value) -> Option<&[Value]> {
    match value {
        Value::Vector(items) | Value::List(items) => Some(items),
        _ => None,
    }
}

/// What has keys and is not a plain map.
fn keyed(value: &Value) -> Option<Map> {
    let of = |keys: &[Keyword]| keys.iter().map(|key| (Value::Keyword(*key), value.get(*key))).collect();
    match value {
        Value::Map(map) => Some(map.as_ref().clone()),
        Value::Shape(shape) => Some(shape.attributes().into_iter().map(|(key, value)| (key.into(), value)).collect()),
        Value::Point(_) => Some(of(&penpot_sync_engine::value::Point::KEYS)),
        Value::Rect(_) => Some(of(&penpot_sync_engine::value::Rect::KEYS)),
        Value::Matrix(_) => Some(of(&penpot_sync_engine::value::Matrix::KEYS)),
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
    let written = Value::from(kw::MODIFIED_AT);
    one.iter()
        .filter(|(key, _)| *key != written)
        .all(|(key, value)| same(value, other.find(key).unwrap_or(&Value::Nil), far))
}

/// Its points, not its bytes.
fn same_drawing(one: &[u8], other: &[u8], far: f64) -> bool {
    let number = |bytes: &[u8; 4]| f64::from(f32::from_le_bytes(*bytes));
    let same_piece = |(one, other): (&[u8; SEGMENT], &[u8; SEGMENT])| {
        let mut numbers = one[KIND..].as_chunks().0.iter().zip(other[KIND..].as_chunks().0);
        one[..KIND] == other[..KIND] && numbers.all(|(one, other)| near(number(one), number(other), far))
    };
    one.len() == other.len() && one.as_chunks().0.iter().zip(other.as_chunks().0).all(same_piece)
}

/// A value whose pictures are what they are, name, size and type, and not their id.
fn pictures_by_look(value: &Value) -> Value {
    match value {
        Value::Fills(fills) => pictures_by_look(&fills.to_plain()),
        Value::Map(map) => {
            let is_picture = map.find(&kw::MTYPE.into()).is_some_and(|mtype| !mtype.is_nil());
            let id = Value::from(kw::ID);
            let kept = map.iter().filter(|(key, _)| !(is_picture && *key == id));
            Value::Map(Arc::new(kept.map(|(key, value)| (key.clone(), pictures_by_look(value))).collect()))
        }
        Value::Vector(items) | Value::List(items) => Value::vector(items.iter().map(pictures_by_look).collect()),
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use penpot_sync_engine::cljs::Uuid;
    use penpot_sync_engine::value::{Point, Shape};

    use super::*;

    #[test]
    fn the_last_decimals_count_only_when_it_is_asked() {
        let list = |number: f64| Value::vector(vec![number.into()]);
        assert!(same(&list(1.0), &list(1.0005), FAR));
        assert!(!same(&list(1.0), &list(1.002), FAR));
        assert!(!same(&list(1.0), &list(1.0 + f64::EPSILON), EXACT));
        assert!(same(&list(1.1), &list(1.1), EXACT));
    }

    #[test]
    fn empty_is_as_missing() {
        assert!(same(&Value::Nil, &Value::vector(vec![]), EXACT));
        assert!(same(&false.into(), &Value::Nil, EXACT));
        assert!(!same(&0.0.into(), &Value::Nil, FAR));
    }

    #[test]
    fn a_date_of_change_does_not_count() {
        let map = |at: f64, x: f64| Value::map([(kw::MODIFIED_AT, at.into()), (kw::X, x.into())]);
        assert!(same(&map(1.0, 2.0), &map(5.0, 2.0), EXACT));
        assert!(!same(&map(1.0, 2.0), &map(1.0, 3.0), EXACT));
    }

    #[test]
    fn layers_and_points_go_by_their_keys() {
        let layer = |x: f64| {
            Value::Shape(Arc::new(
                [(kw::X, Value::from(x)), (kw::SHAPES, Value::Nil)].into_iter().collect::<Shape>(),
            ))
        };
        assert!(same(&layer(1.0), &layer(1.0001), FAR));
        assert!(!same(&layer(1.0), &layer(1.0001), EXACT));
        let point = |x: f64| Value::from(Point::new(x, 2.0));
        assert!(same(&point(1.0), &point(1.0001), FAR));
        assert!(same(&point(1.0), &Value::map([(kw::X, 1.0.into()), (kw::Y, 2.0.into())]), EXACT));
    }

    #[test]
    fn the_order_of_the_sets_of_tokens_counts() {
        let sets = |names: [&str; 2]| {
            let pairs = names.map(|name| Value::vector(vec![name.into(), 1.0.into()]));
            Value::Tagged(Arc::new(("ordered-map".into(), Value::vector(pairs.to_vec()))))
        };
        assert!(same(&sets(["a", "b"]), &sets(["a", "b"]), EXACT));
        assert!(!same(&sets(["a", "b"]), &sets(["b", "a"]), FAR));
    }

    #[test]
    fn the_server_gives_its_own_id_to_a_picture() {
        let fill = |id: u64, name: &str| {
            let picture = [
                (kw::ID, Value::from(Uuid::numbered(id))),
                (kw::NAME, name.into()),
                (kw::MTYPE, "image/png".into()),
            ];
            Value::vector(vec![Value::map([(kw::FILL_IMAGE, Value::map(picture))])])
        };
        assert!(as_saved(&fill(1, "a"), &fill(2, "a"), EXACT));
        assert!(!as_saved(&fill(1, "a"), &fill(2, "b"), EXACT));
        assert!(!same(&fill(1, "a"), &fill(2, "a"), FAR));
    }
}
