// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `=` of ClojureScript: a vector is equal to a list with the same things, a record only to another of its type, a map whatever its order.

use super::{Map, Value};

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Nil, Self::Nil) => true,
            (Self::Bool(a), Self::Bool(b)) => a == b,
            (Self::Number(a), Self::Number(b)) => a == b,
            (Self::Text(a), Self::Text(b)) => a == b,
            (Self::Keyword(a), Self::Keyword(b)) => a == b,
            (Self::Uuid(a), Self::Uuid(b)) => a == b,
            (Self::Date(a), Self::Date(b)) => a == b,
            (Self::Vector(a) | Self::List(a), Self::Vector(b) | Self::List(b)) => std::ptr::eq(a, b) || a == b,
            (Self::Set(a), Self::Set(b)) => same_things(a, b),
            (Self::Map(a), Self::Map(b)) => a == b,
            (Self::Point(a), Self::Point(b)) => a == b,
            (Self::Matrix(a), Self::Matrix(b)) => a == b,
            (Self::Rect(a), Self::Rect(b)) => a == b,
            (Self::Shape(a), Self::Shape(b)) => a == b,
            (Self::Fills(a), Self::Fills(b)) => a == b,
            (Self::Path(a), Self::Path(b)) => a == b,
            (Self::Tagged(a), Self::Tagged(b)) => a.0 == b.0 && same_tagged(&a.0, &a.1, &b.1),
            (Self::Tagged(tagged), plain) | (plain, Self::Tagged(tagged)) => same_as_ordered(&tagged.0, &tagged.1, plain),
            _ => false,
        }
    }
}

fn same_things(a: &[Value], b: &[Value]) -> bool {
    std::ptr::eq(a, b) || (a.len() == b.len() && a.iter().all(|item| b.contains(item)))
}

fn same_tagged(tag: &str, a: &Value, b: &Value) -> bool {
    match tag {
        "ordered-set" => matches!((a.items(), b.items()), (Some(a), Some(b)) if same_things(a, b)),
        "ordered-map" => matches!((pairs(a), pairs(b)), (Some(a), Some(b)) if a == b),
        _ => a == b,
    }
}

/// An ordered map or set is equal to the plain one with the same things.
fn same_as_ordered(tag: &str, content: &Value, plain: &Value) -> bool {
    match (tag, plain) {
        ("ordered-set", Value::Set(items)) => content.items().is_some_and(|content| same_things(content, items)),
        ("ordered-map", Value::Map(map)) => pairs(content).is_some_and(|content| content == **map),
        _ => false,
    }
}

fn pairs(content: &Value) -> Option<Map> {
    let pair = |item: &Value| match item.items()? {
        [key, value] => Some((key.clone(), value.clone())),
        _ => None,
    };
    content.items()?.iter().map(pair).collect()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    fn tagged(tag: &str, content: Vec<Value>) -> Value {
        Value::Tagged(Arc::new((tag.into(), Value::vector(content))))
    }

    #[test]
    fn lists_and_sets() {
        let items = vec![Value::from(1.0), Value::from("a")];
        let turned = vec![Value::from("a"), Value::from(1.0)];
        assert_eq!(Value::vector(items.clone()), Value::List(Arc::new(items.clone())));
        assert_ne!(Value::vector(items.clone()), Value::vector(turned.clone()));
        assert_eq!(Value::set(items.clone()), Value::set(turned.clone()));
        assert_ne!(Value::set(items.clone()), Value::vector(items.clone()));
        assert_eq!(tagged("ordered-set", items), Value::set(turned));
    }

    #[test]
    fn numbers() {
        assert_eq!(Value::from(0.0), Value::from(-0.0));
        assert_ne!(Value::from(f64::NAN), Value::from(f64::NAN));
    }

    #[test]
    fn an_ordered_map_is_as_the_plain_one() {
        let pair = Value::vector(vec![Value::from("a"), Value::from(1.0)]);
        let plain: Map = [(Value::from("a"), Value::from(1.0))].into_iter().collect();
        assert_eq!(tagged("ordered-map", vec![pair]), Value::Map(Arc::new(plain)));
    }
}
