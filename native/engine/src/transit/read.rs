// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Reads transit straight into values, without its whole text nor a tree of JSON in between. From `com.cognitect.transit.impl.decoder`.

use std::fmt;
use std::sync::Arc;

use serde::de::{DeserializeSeed, Deserializer, Error, SeqAccess, Visitor};

use super::opening::{First, Opening};
use super::read_text::{Text, parse};
use super::{OBJECTS_MAP, cache, read_tags};
use crate::value::{Map, Pool, Value};

pub fn read(json: &str, pool: &mut Pool) -> Result<Value, String> {
    document(serde_json::Deserializer::from_str(json), pool)
}

/// The same from a file, that is never whole in memory.
pub fn read_from(source: impl std::io::Read, pool: &mut Pool) -> Result<Value, String> {
    document(
        serde_json::Deserializer::from_reader(std::io::BufReader::with_capacity(1 << 16, source)),
        pool,
    )
}

fn document<'de, R: serde_json::de::Read<'de>>(mut source: serde_json::Deserializer<R>, pool: &mut Pool) -> Result<Value, String> {
    let mut reader = Reader {
        pool,
        cache: Vec::new(),
        next: 0,
    };
    let read = Node {
        reader: &mut reader,
        as_key: false,
    }
    .deserialize(&mut source);
    let text = read.and_then(|text| source.end().map(|()| text)).map_err(|error| error.to_string())?;
    value(text)
}

fn value(text: Text) -> Result<Value, String> {
    match text {
        Text::Value(value) => Ok(value),
        Text::Tag(tag) => Err(format!("the tag {tag} has nothing after it")),
    }
}

struct Reader<'p> {
    pool: &'p mut Pool,
    cache: Vec<Text>,
    next: usize,
}

impl Reader<'_> {
    fn text(&mut self, text: &str, as_key: bool) -> Result<Text, String> {
        if cache::is_cacheable(text, as_key) {
            let read = parse(text, self.pool)?;
            if self.next == cache::MAX_ENTRIES {
                self.next = 0;
            }
            if self.next < self.cache.len() {
                self.cache[self.next] = read.clone();
            } else {
                self.cache.push(read.clone());
            }
            self.next += 1;
            Ok(read)
        } else if cache::is_code(text) {
            let known = cache::place(text).and_then(|at| self.cache.get(at));
            known.cloned().ok_or_else(|| format!("nothing was said before for the code {text}"))
        } else {
            parse(text, self.pool)
        }
    }
}

pub struct Node<'a> {
    reader: &'a mut (dyn Scope + 'a),
    as_key: bool,
}

/// A `Reader`, whatever the time that its pool lives.
trait Scope {
    fn text(&mut self, text: &str, as_key: bool) -> Result<Text, String>;
    fn pool(&mut self) -> &mut Pool;
}

impl Scope for Reader<'_> {
    fn text(&mut self, text: &str, as_key: bool) -> Result<Text, String> {
        Reader::text(self, text, as_key)
    }

    fn pool(&mut self) -> &mut Pool {
        self.pool
    }
}

impl<'de> DeserializeSeed<'de> for Node<'_> {
    type Value = Text;

    fn deserialize<D: Deserializer<'de>>(self, source: D) -> Result<Text, D::Error> {
        source.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Node<'_> {
    type Value = Text;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("transit")
    }

    fn visit_unit<E: Error>(self) -> Result<Text, E> {
        Ok(Text::Value(Value::Nil))
    }

    fn visit_bool<E: Error>(self, value: bool) -> Result<Text, E> {
        Ok(Text::Value(Value::Bool(value)))
    }

    fn visit_i64<E: Error>(self, value: i64) -> Result<Text, E> {
        Ok(Text::Value(Value::Number(value as f64)))
    }

    fn visit_u64<E: Error>(self, value: u64) -> Result<Text, E> {
        Ok(Text::Value(Value::Number(value as f64)))
    }

    fn visit_f64<E: Error>(self, value: f64) -> Result<Text, E> {
        Ok(Text::Value(Value::Number(value)))
    }

    fn visit_str<E: Error>(self, text: &str) -> Result<Text, E> {
        self.reader.text(text, self.as_key).map_err(Error::custom)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut source: A) -> Result<Text, A::Error> {
        let reader = self.reader;
        let first = match source.next_element_seed(First(Node { reader, as_key: false }))? {
            None => return Ok(Text::Value(Value::vector(Vec::new()))),
            Some(Opening::Map) => return Ok(Text::Value(Value::Map(Arc::new(map(reader, source, next)?)))),
            Some(Opening::Other(Text::Tag(tag))) => return tagged(reader, &tag, source).map(Text::Value),
            Some(Opening::Other(Text::Value(value))) => reader.pool().value(value),
        };
        let mut items = vec![first];
        while let Some(item) = next(reader, false, &mut source)? {
            items.push(item);
        }
        items.shrink_to_fit();
        Ok(Text::Value(Value::vector(items)))
    }
}

/// The next value of an array, that is kept once if it was already there. Only here, where it is known that it stays: what a tag holds goes away.
fn next<'de, A: SeqAccess<'de>>(reader: &mut dyn Scope, as_key: bool, source: &mut A) -> Result<Option<Value>, A::Error> {
    let read = next_alone(reader, as_key, source)?;
    Ok(read.map(|value| reader.pool().value(value)))
}

fn next_alone<'de, A: SeqAccess<'de>>(reader: &mut dyn Scope, as_key: bool, source: &mut A) -> Result<Option<Value>, A::Error> {
    let read = source.next_element_seed(Node { reader, as_key })?;
    read.map(value).transpose().map_err(Error::custom)
}

type Next<A, E> = fn(&mut dyn Scope, bool, &mut A) -> Result<Option<Value>, E>;

/// `["^ ", key, value, ...]`.
fn map<'de, A: SeqAccess<'de>>(reader: &mut dyn Scope, mut source: A, next_value: Next<A, A::Error>) -> Result<Map, A::Error> {
    let mut map = Map::default();
    while let Some(key) = next(reader, true, &mut source)? {
        let value = next_value(reader, false, &mut source)?;
        map.insert(key, value.ok_or_else(|| Error::custom("a map has a key without its value"))?);
    }
    map.shrink();
    Ok(map)
}

/// `["~#tag", content]`.
fn tagged<'de, A: SeqAccess<'de>>(reader: &mut dyn Scope, tag: &str, mut source: A) -> Result<Value, A::Error> {
    let content = if tag == OBJECTS_MAP {
        source.next_element_seed(Layers(reader))?
    } else {
        next_alone(reader, false, &mut source)?
    };
    let content = content.ok_or_else(|| Error::custom(format!("the tag {tag} has nothing after it")))?;
    if next(reader, false, &mut source)?.is_some() {
        return Err(Error::custom(format!("the tag {tag} has more than one thing after it")));
    }
    read_tags::read(tag, content, reader.pool()).map_err(Error::custom)
}

/// The map of `OBJECTS_MAP`.
struct Layers<'a>(&'a mut dyn Scope);

impl<'de> DeserializeSeed<'de> for Layers<'_> {
    type Value = Value;

    fn deserialize<D: Deserializer<'de>>(self, source: D) -> Result<Value, D::Error> {
        source.deserialize_seq(self)
    }
}

impl<'de> Visitor<'de> for Layers<'_> {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a map of layers")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut source: A) -> Result<Value, A::Error> {
        match source.next_element_seed(First(Node {
            reader: self.0,
            as_key: false,
        }))? {
            Some(Opening::Map) => Ok(Value::Map(Arc::new(map(self.0, source, next_layer)?))),
            _ => Err(Error::custom("the layers of a page are not a map")),
        }
    }
}

/// A layer that is a text, with transit of its own inside.
fn next_layer<'de, A: SeqAccess<'de>>(reader: &mut dyn Scope, _as_key: bool, source: &mut A) -> Result<Option<Value>, A::Error> {
    source.next_element_seed(Layer(reader))
}

struct Layer<'a>(&'a mut dyn Scope);

impl<'de> DeserializeSeed<'de> for Layer<'_> {
    type Value = Value;

    fn deserialize<D: Deserializer<'de>>(self, source: D) -> Result<Value, D::Error> {
        source.deserialize_str(self)
    }
}

impl Visitor<'_> for Layer<'_> {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a layer as a text")
    }

    fn visit_str<E: Error>(self, text: &str) -> Result<Value, E> {
        read(text, self.0.pool()).map_err(Error::custom)
    }
}
