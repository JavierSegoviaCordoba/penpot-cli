// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What each tag of transit is read into. The ones without a type of their own are kept as they came.

use std::sync::Arc;

use super::base64;
use crate::value::{Fills, Map, Matrix, Point, Pool, Rect, Shape, Value};

pub fn read(tag: &str, content: Value, pool: &mut Pool) -> Result<Value, String> {
    let value = match (tag, content) {
        ("'", content) => content,
        ("shape", Value::Map(map)) => return shape(&map, pool),
        ("set", Value::Vector(items)) => Value::Set(items),
        ("list", Value::Vector(items)) => Value::List(items),
        ("cmap", Value::Vector(items)) => Value::Map(Arc::new(pairs(&items)?)),
        ("point", Value::Map(map)) => Point::from_map(&map).map_or_else(|| kept(tag, Value::Map(map)), Value::from),
        ("matrix", Value::Map(map)) => Matrix::from_map(&map).map_or_else(|| kept(tag, Value::Map(map)), Value::from),
        ("rect", Value::Map(map)) => Rect::from_map(&map).map_or_else(|| kept(tag, Value::Map(map)), Value::from),
        ("penpot/fills", content) => Value::Fills(Arc::new(Fills::from_plain(&content)?)),
        ("penpot/path-data", content) => Value::Path(Arc::new(bytes(&content).ok_or("the lines of a path are not bytes")?)),
        (tag, content) => kept(tag, content),
    };
    Ok(value)
}

fn bytes(content: &Value) -> Option<Vec<u8>> {
    match content {
        Value::Tagged(tagged) if &*tagged.0 == "b" => base64::decode(tagged.1.as_text()?),
        _ => None,
    }
}

fn kept(tag: &str, content: Value) -> Value {
    Value::Tagged(Arc::new((tag.into(), content)))
}

fn pairs(items: &[Value]) -> Result<Map, String> {
    match items.as_chunks() {
        (pairs, []) => Ok(pairs.iter().cloned().map(|[key, value]| (key, value)).collect()),
        _ => Err("a map has a key without its value".into()),
    }
}

fn shape(map: &Map, pool: &mut Pool) -> Result<Value, String> {
    let attribute = |(key, value): &(Value, Value)| key.as_keyword().map(|key| (key, value.clone()));
    let shape: Shape = map
        .iter()
        .map(attribute)
        .collect::<Option<_>>()
        .ok_or("a layer has a key that is not a keyword")?;
    Ok(Value::Shape(Arc::new(pool.shape(shape))))
}
