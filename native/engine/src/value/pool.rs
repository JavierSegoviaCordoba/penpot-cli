// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Keeps once what is repeated in the files that are read with it. Two values are the same here only if they are written the same:
//! a zero is not a negative zero, and a map with its keys in another order is another map.

use std::hash::{BuildHasher, Hash, Hasher};
use std::sync::Arc;

use hashbrown::HashTable;
use rustc_hash::{FxBuildHasher, FxHasher};

use super::shape::Attributes;
use super::{Shape, Value};

/// A bigger map is a part of the file and not a value that is repeated.
const MAX_MAP: usize = 64;

#[derive(Default)]
pub struct Pool {
    values: HashTable<Value>,
    styles: HashTable<Arc<Attributes>>,
}

impl Pool {
    /// The value that was given before, if it was the same. What it holds has to come from here too.
    pub fn value(&mut self, value: Value) -> Value {
        if !is_shared(&value) {
            return value;
        }
        let hash = hash_one(|state| content_hash(&value, state));
        if let Some(known) = self.values.find(hash, |known| same_content(known, &value)) {
            return known.clone();
        }
        self.values
            .insert_unique(hash, value.clone(), |known| hash_one(|state| content_hash(known, state)));
        value
    }

    pub fn text(&mut self, text: &str) -> Value {
        let hash = hash_one(|state| text_hash(text, state));
        if let Some(known) = self.values.find(hash, |known| known.as_text() == Some(text)) {
            return known.clone();
        }
        let value = Value::text(text);
        self.values
            .insert_unique(hash, value.clone(), |known| hash_one(|state| content_hash(known, state)));
        value
    }

    /// A layer that has its style in common with the ones before.
    pub fn shape(&mut self, mut shape: Shape) -> Shape {
        let style = shape.style_mut();
        let hash = hash_one(|state| attributes_hash(style, state));
        let same =
            |known: &Arc<Attributes>| known.len() == style.len() && known.iter().zip(style.iter()).all(|(a, b)| a.0 == b.0 && identical(&a.1, &b.1));
        if let Some(known) = self.styles.find(hash, same) {
            *style = known.clone();
        } else {
            self.styles
                .insert_unique(hash, style.clone(), |known| hash_one(|state| attributes_hash(known, state)));
        }
        shape
    }
}

fn is_shared(value: &Value) -> bool {
    match value {
        Value::Nil | Value::Bool(_) | Value::Number(_) | Value::Keyword(_) | Value::Uuid(_) | Value::Date(_) | Value::Shape(_) => false,
        // These are of a place, that a layer keeps in another way.
        Value::Point(_) | Value::Rect(_) => false,
        Value::Vector(items) => !matches!(items.first(), Some(Value::Point(_))),
        Value::Map(map) => map.len() <= MAX_MAP,
        _ => true,
    }
}

fn hash_one(write: impl FnOnce(&mut FxHasher)) -> u64 {
    let mut state = FxBuildHasher.build_hasher();
    write(&mut state);
    state.finish()
}

fn text_hash(text: &str, state: &mut FxHasher) {
    state.write_u8(0);
    text.hash(state);
}

fn attributes_hash(attributes: &Attributes, state: &mut FxHasher) {
    for (key, value) in attributes {
        key.hash(state);
        identity_hash(value, state);
    }
}

/// The hash of what a value holds, each thing by its identity.
fn content_hash(value: &Value, state: &mut FxHasher) {
    if let Value::Text(text) = value {
        return text_hash(text, state);
    }
    std::mem::discriminant(value).hash(state);
    match value {
        Value::Vector(items) | Value::List(items) | Value::Set(items) => items.iter().for_each(|item| identity_hash(item, state)),
        Value::Map(map) => map.iter().for_each(|(key, value)| {
            identity_hash(key, state);
            identity_hash(value, state);
        }),
        Value::Point(point) => hash_numbers(&point.numbers(), state),
        Value::Matrix(matrix) => hash_numbers(&matrix.numbers(), state),
        Value::Rect(rect) => hash_numbers(&rect.numbers(), state),
        Value::Path(bytes) => bytes.hash(state),
        Value::Tagged(tagged) => {
            tagged.0.hash(state);
            identity_hash(&tagged.1, state);
        }
        Value::Fills(fills) => state.write_usize(fills.0.len()),
        simple => identity_hash(simple, state),
    }
}

fn hash_numbers(numbers: &[f64], state: &mut FxHasher) {
    numbers.iter().for_each(|number| state.write_u64(number.to_bits()));
}

fn identity_hash(value: &Value, state: &mut FxHasher) {
    std::mem::discriminant(value).hash(state);
    match value {
        Value::Nil => {}
        Value::Bool(value) => value.hash(state),
        Value::Number(number) => number.to_bits().hash(state),
        Value::Keyword(keyword) => keyword.hash(state),
        Value::Uuid(id) => id.hash(state),
        Value::Date(ms) => ms.hash(state),
        shared => address(shared).hash(state),
    }
}

fn address(value: &Value) -> usize {
    match value {
        Value::Text(held) => Arc::as_ptr(held).addr(),
        Value::Vector(held) | Value::List(held) | Value::Set(held) => Arc::as_ptr(held).addr(),
        Value::Map(held) => Arc::as_ptr(held).addr(),
        Value::Point(held) => Arc::as_ptr(held).addr(),
        Value::Matrix(held) => Arc::as_ptr(held).addr(),
        Value::Rect(held) => Arc::as_ptr(held).addr(),
        Value::Shape(held) => Arc::as_ptr(held).addr(),
        Value::Fills(held) => Arc::as_ptr(held).addr(),
        Value::Path(held) => Arc::as_ptr(held).addr(),
        Value::Tagged(held) => Arc::as_ptr(held).addr(),
        _ => 0,
    }
}

/// The same value, or the same place in memory.
fn identical(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Nil, Value::Nil) => true,
        (Value::Bool(a), Value::Bool(b)) => a == b,
        (Value::Number(a), Value::Number(b)) => a.to_bits() == b.to_bits(),
        (Value::Keyword(a), Value::Keyword(b)) => a == b,
        (Value::Uuid(a), Value::Uuid(b)) => a == b,
        (Value::Date(a), Value::Date(b)) => a == b,
        _ => std::mem::discriminant(a) == std::mem::discriminant(b) && address(a) == address(b) && address(a) != 0,
    }
}

fn same_content(a: &Value, b: &Value) -> bool {
    let same_items = |a: &[Value], b: &[Value]| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| identical(a, b));
    let same_numbers = |a: &[f64], b: &[f64]| a.iter().zip(b).all(|(a, b)| a.to_bits() == b.to_bits());
    match (a, b) {
        (Value::Text(a), Value::Text(b)) => a == b,
        (Value::Vector(a), Value::Vector(b)) | (Value::List(a), Value::List(b)) | (Value::Set(a), Value::Set(b)) => same_items(a, b),
        (Value::Map(a), Value::Map(b)) => a.len() == b.len() && a.iter().zip(b.iter()).all(|(a, b)| identical(&a.0, &b.0) && identical(&a.1, &b.1)),
        (Value::Point(a), Value::Point(b)) => same_numbers(&a.numbers(), &b.numbers()),
        (Value::Matrix(a), Value::Matrix(b)) => same_numbers(&a.numbers(), &b.numbers()),
        (Value::Rect(a), Value::Rect(b)) => same_numbers(&a.numbers(), &b.numbers()),
        (Value::Fills(a), Value::Fills(b)) => a == b,
        (Value::Path(a), Value::Path(b)) => a == b,
        (Value::Tagged(a), Value::Tagged(b)) => a.0 == b.0 && identical(&a.1, &b.1),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cljs::kw;

    #[test]
    fn the_same_is_kept_once() {
        let mut pool = Pool::default();
        let mut line = |opacity: f64| {
            let color = pool.text("#ffffff");
            pool.value(Value::map([(kw::COLOR, color), (kw::OPACITY, opacity.into())]))
        };
        let (a, b, zero, negative) = (line(0.5), line(0.5), line(0.0), line(-0.0));
        assert!(identical(&a, &b));
        assert!(!identical(&a, &zero));
        assert!(!identical(&zero, &negative));
    }

    #[test]
    fn layers_with_the_same_style_share_it() {
        let mut pool = Pool::default();
        let mut layer = |name: &str, opacity: f64| {
            let attributes = [(kw::NAME, Value::text(name)), (kw::OPACITY, opacity.into())];
            pool.shape(attributes.into_iter().collect())
        };
        let (a, mut b, c) = (layer("A", 1.0), layer("B", 1.0), layer("C", 0.5));
        assert!(a.shares_style(&b));
        assert!(!a.shares_style(&c));
        b.set(kw::OPACITY, 0.25);
        assert_eq!(a.get(kw::OPACITY), Value::from(1.0));
    }
}
