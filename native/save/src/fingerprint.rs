// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A number that says what a value is, so that a whole file can be compared with what it has to be without keeping it in memory. Two values have the same
//! one when `same::as_saved` says that they are the same with no tolerance: nothing is as empty, a date does not count, nor the id of a picture.

use std::hash::{DefaultHasher, Hasher};

use penpot_sync_engine::cljs::{Keyword, kw};
use penpot_sync_engine::value::{Map, Matrix, Point, Rect, Value};

const NOTHING: u64 = 0;

#[derive(Clone, Copy)]
enum Kind {
    Yes = 1,
    Number,
    Text,
    Keyword,
    Uuid,
    Date,
    Row,
    Set,
    Keyed,
    Path,
    Tagged,
}

fn start(kind: Kind) -> DefaultHasher {
    let mut state = DefaultHasher::new();
    state.write_u8(kind as u8);
    state
}

fn of_bytes(kind: Kind, bytes: &[u8]) -> u64 {
    let mut state = start(kind);
    state.write(bytes);
    state.finish()
}

pub fn of(value: &Value) -> u64 {
    match value {
        Value::Nil | Value::Bool(false) => NOTHING,
        Value::Bool(true) => of_bytes(Kind::Yes, &[]),
        // A zero and a negative zero are equal.
        Value::Number(number) => of_bytes(Kind::Number, &(number + 0.0).to_bits().to_le_bytes()),
        Value::Text(text) => of_bytes(Kind::Text, text.as_bytes()),
        Value::Keyword(keyword) => of_bytes(Kind::Keyword, keyword.name().as_bytes()),
        Value::Uuid(id) => of_bytes(Kind::Uuid, &id.as_u128().to_le_bytes()),
        Value::Date(date) => of_bytes(Kind::Date, &date.to_le_bytes()),
        Value::Vector(items) | Value::List(items) => in_order(items),
        Value::Set(items) if items.is_empty() => NOTHING,
        Value::Set(items) => in_any_order(Kind::Set, items.iter().map(of)),
        Value::Map(map) => of_map(map),
        Value::Shape(shape) => of_keys(shape.attributes().iter().map(|(key, value)| (*key, value.clone()))),
        Value::Point(point) => of_keys(numbers(Point::KEYS, point.numbers())),
        Value::Matrix(matrix) => of_keys(numbers(Matrix::KEYS, matrix.numbers())),
        Value::Rect(rect) => of_keys(numbers(Rect::KEYS, rect.numbers())),
        Value::Fills(fills) => of(&fills.to_plain()),
        Value::Path(bytes) => of_bytes(Kind::Path, bytes),
        Value::Tagged(tagged) => {
            let mut state = start(Kind::Tagged);
            state.write(tagged.0.as_bytes());
            state.write_u64(of(&tagged.1));
            state.finish()
        }
    }
}

fn numbers<const N: usize>(keys: [Keyword; N], numbers: [f64; N]) -> impl Iterator<Item = (Keyword, Value)> {
    keys.into_iter().zip(numbers.map(Value::Number))
}

fn in_order(items: &[Value]) -> u64 {
    if items.is_empty() {
        return NOTHING;
    }
    let mut state = start(Kind::Row);
    items.iter().for_each(|item| state.write_u64(of(item)));
    state.finish()
}

fn in_any_order(kind: Kind, items: impl Iterator<Item = u64>) -> u64 {
    let (mut count, mut sum, mut mixed) = (0_u64, 0_u64, 0_u64);
    for item in items {
        count += 1;
        sum = sum.wrapping_add(item);
        mixed ^= item.rotate_left(29).wrapping_mul(item | 1);
    }
    let mut state = start(kind);
    [count, sum, mixed].into_iter().for_each(|part| state.write_u64(part));
    state.finish()
}

fn entry(key: u64, value: u64) -> u64 {
    let mut state = DefaultHasher::new();
    state.write_u64(key);
    state.write_u64(value);
    state.finish()
}

fn of_keys(entries: impl Iterator<Item = (Keyword, Value)>) -> u64 {
    let counted = entries.filter(|(key, _)| *key != kw::MODIFIED_AT);
    let counted = counted
        .map(|(key, value)| (of(&key.into()), of(&value)))
        .filter(|(_, value)| *value != NOTHING);
    in_any_order(Kind::Keyed, counted.map(|(key, value)| entry(key, value)))
}

fn of_map(map: &Map) -> u64 {
    if map.is_empty() {
        return NOTHING;
    }
    let is_picture = !map.get(kw::MTYPE).is_nil();
    let counts = |key: &Value| *key != Value::from(kw::MODIFIED_AT) && !(is_picture && *key == Value::from(kw::ID));
    let counted = map.iter().filter(|(key, _)| counts(key)).map(|(key, value)| (of(key), of(value)));
    in_any_order(
        Kind::Keyed,
        counted.filter(|(_, value)| *value != NOTHING).map(|(key, value)| entry(key, value)),
    )
}

#[cfg(test)]
mod tests {
    use penpot_sync_engine::cljs::Uuid;
    use penpot_sync_engine::value::Shape;

    use super::*;
    use crate::same::{EXACT, as_saved, same};

    fn some_values() -> Vec<Value> {
        let point = Point::new(1.0, 2.0);
        let picture = |id: u64| {
            Value::map([
                (kw::ID, Uuid::numbered(id).into()),
                (kw::MTYPE, "image/png".into()),
                (kw::WIDTH, 2.0.into()),
            ])
        };
        let layer: Shape = [(kw::X, 1.0.into()), (kw::Y, 2.0.into())].into_iter().collect();
        vec![
            Value::Nil,
            false.into(),
            true.into(),
            0.0.into(),
            (-0.0).into(),
            1.0.into(),
            (1.0 + f64::EPSILON).into(),
            "a".into(),
            kw::A.into(),
            Uuid::numbered(1).into(),
            Uuid::numbered(2).into(),
            Value::Date(1),
            Value::vector(vec![]),
            Value::set(vec![]),
            Value::vector(vec![1.0.into(), 2.0.into()]),
            Value::vector(vec![2.0.into(), 1.0.into()]),
            Value::set(vec![1.0.into(), 2.0.into()]),
            Value::set(vec![2.0.into(), 1.0.into()]),
            point.into(),
            Value::Shape(layer.into()),
            Value::map([(kw::X, 1.0.into()), (kw::Y, 2.0.into())]),
            Value::map([
                (kw::X, 1.0.into()),
                (kw::Y, 2.0.into()),
                (kw::MODIFIED_AT, 7.0.into()),
                (kw::NAME, Value::Nil),
            ]),
            Value::map([(kw::X, 2.0.into()), (kw::Y, 1.0.into())]),
            picture(1),
            picture(2),
            Value::vector(vec![picture(1)]),
            Value::vector(vec![picture(2)]),
        ]
    }

    #[test]
    fn it_is_the_same_when_the_values_are() {
        for one in some_values() {
            for other in some_values() {
                // All that is as nothing is one thing here, also a no against an empty list.
                let is_same = as_saved(&one, &other, EXACT) || [&one, &other].iter().all(|value| same(value, &Value::Nil, EXACT));
                assert_eq!(of(&one) == of(&other), is_same, "{one:?} {other:?}");
            }
        }
    }
}
