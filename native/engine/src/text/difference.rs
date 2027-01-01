// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What changes from a content of a text to another: `compare-text-content` and what is asked of it.

use std::collections::BTreeSet;

use super::attributes::{equal_attrs, get_first_paragraph_text_attrs};
use super::equal::equal;
use super::parse_float::parse_float;
use super::tree::{children, entries, is_text_node, look, transform_nodes, walk_order};
use crate::cljs::{Keyword, js, kw};
use crate::refused::{Refused, Result};
use crate::value::{Map, Value};

/// What is said of a text and of an attribute that are not the same.
#[derive(Clone, Copy, PartialEq)]
enum Ask {
    Type,
    Attrs,
}

/// `get-diff-type`: which of `:text-content-text`, `:text-content-attribute` and `:text-content-structure` change. It is a set, in no
/// order that means something.
pub fn get_diff_type(a: &Value, b: &Value) -> Result<Vec<Keyword>> {
    Ok(compare(a, b, Ask::Type)?.into_iter().collect())
}

/// `get-diff-attrs`: the attributes that change, as a set too. The height of line of a piece of text does not count.
pub fn get_diff_attrs(a: &Value, b: &Value) -> Result<Vec<Keyword>> {
    let strip = |content: &Value| transform_nodes(content, &|node| Ok(without_line_height(node)));
    let (a, b) = (strip(a)?, strip(b)?);
    let mut found = compare(&a, &b, Ask::Attrs)?;
    if found.remove(&kw::TEXT_CONTENT_STRUCTURE) {
        let attrs = get_first_paragraph_text_attrs(&a)?;
        if equal_attrs(&a, &attrs)? && equal_attrs(&b, &attrs)? {
            found.clear();
        }
    }
    Ok(found.into_iter().collect())
}

fn without_line_height(node: &Value) -> Option<Value> {
    let key = Value::from(kw::LINE_HEIGHT);
    let map = node.as_map().filter(|map| is_text_node(node) && map.find(&key).is_some())?;
    let mut map = map.clone();
    map.remove(&key);
    Some(Value::Map(map.into()))
}

/// `compare-text-content`.
fn compare(a: &Value, b: &Value, ask: Ask) -> Result<BTreeSet<Keyword>> {
    if matches!(a, Value::Shape(_)) || matches!(b, Value::Shape(_)) {
        return Err(Refused::new("there is a layer inside of a text"));
    }
    let mut found = BTreeSet::new();
    if equal(a, b)? {
        return Ok(found);
    }
    if a.as_map().is_none() || b.as_map().is_none() {
        return Ok([kw::TEXT_CONTENT_STRUCTURE].into());
    }
    for key in both_keys(a, b)? {
        let (old, new) = (look(a, key), look(b, key));
        if key == kw::CHILDREN {
            let (a, b) = (children(a)?, children(b)?);
            if a.len() != b.len() {
                // It takes the place of what was found before, so the order of the keys matters.
                found = [kw::TEXT_CONTENT_STRUCTURE].into();
                continue;
            }
            for (a, b) in a.iter().zip(b) {
                found.extend(compare(a, b, ask)?);
            }
        } else if key == kw::TEXT {
            if ask == Ask::Type && !equal(old, new)? {
                found.insert(kw::TEXT_CONTENT_TEXT);
            }
        } else if attribute_changes(key, old, new)? {
            found.insert(if ask == Ask::Type { kw::TEXT_CONTENT_ATTRIBUTE } else { key });
        }
    }
    Ok(found)
}

/// The keys of both in the order in which ClojureScript walks `(disj (set/union (set (keys a)) (set (keys b))) :key)`.
fn both_keys(a: &Value, b: &Value) -> Result<Vec<Keyword>> {
    let set = |node| -> Result<Map> { Ok(entries(node)?.into_iter().map(|(key, _)| (key.clone(), Value::Nil)).collect()) };
    let (a, b) = (set(a)?, set(b)?);
    let (mut all, added) = if a.len() < b.len() { (b, a) } else { (a, b) };
    for (key, _) in walk_order(&added)? {
        all.insert(key.clone(), Value::Nil);
    }
    all.remove(&kw::KEY.into());
    // A key that is not a keyword is no attribute of a text.
    Ok(walk_order(&all)?.into_iter().filter_map(|(key, _)| key.as_keyword()).collect())
}

/// `text-node-attrs` with the values of `default-text-attrs`. `None` when the key is not one of them.
fn default_of(key: Keyword) -> Option<Option<&'static str>> {
    Some(match key {
        kw::TYPOGRAPHY_REF_ID | kw::TYPOGRAPHY_REF_FILE | kw::FILLS => None,
        kw::FONT_ID | kw::FONT_FAMILY => Some("sourcesanspro"),
        kw::FONT_VARIANT_ID => Some("regular"),
        kw::FONT_SIZE => Some("14"),
        kw::FONT_WEIGHT => Some("400"),
        kw::FONT_STYLE => Some("normal"),
        kw::LINE_HEIGHT => Some("1.2"),
        kw::LETTER_SPACING => Some("0"),
        kw::TEXT_DECORATION | kw::TEXT_TRANSFORM => Some("none"),
        _ => return None,
    })
}

/// `compare-text-attr`: nothing, an empty thing and the default are the same, and so are two numbers that are close.
fn attribute_changes(key: Keyword, a: &Value, b: &Value) -> Result<bool> {
    let Some(default) = default_of(key) else { return Ok(false) };
    let (a, b) = (normalized(a, default)?, normalized(b, default)?);
    if equal(&a, &b)? {
        return Ok(false);
    }
    let number = |value: &Value| value.as_text().and_then(parse_float);
    let close = number(&a).zip(number(&b)).is_some_and(|(a, b)| (a - b).abs() <= 0.001);
    Ok(!close)
}

fn normalized(value: &Value, default: Option<&str>) -> Result<Value> {
    let value = match value {
        Value::Number(number) => Value::text(&number_text(*number)),
        value => value.clone(),
    };
    let nothing = match &value {
        Value::Nil => true,
        Value::Text(text) => text.is_empty() || default == Some(text),
        Value::Vector(items) | Value::List(items) | Value::Set(items) => items.is_empty(),
        Value::Map(map) => map.is_empty(),
        Value::Tagged(tagged) => return Err(Refused::new(format!("an attribute of a text has the type {}", tagged.0))),
        // `Fills` is not a collection for `coll?`: without any fill it is still something.
        _ => false,
    };
    Ok(if nothing { Value::Nil } else { value })
}

/// `(str number)`.
fn number_text(number: f64) -> String {
    let mut text = String::new();
    js::write_number(number, &mut text);
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(text: &str, size: impl Into<Value>) -> Value {
        Value::map([(kw::TEXT, text.into()), (kw::FONT_SIZE, size.into())])
    }

    fn paragraph(pieces: Vec<Value>) -> Value {
        Value::map([(kw::TYPE, "paragraph".into()), (kw::CHILDREN, Value::vector(pieces))])
    }

    fn kinds(a: &Value, b: &Value) -> Vec<Keyword> {
        get_diff_type(a, b).unwrap()
    }

    #[test]
    fn each_kind_of_difference() {
        let old = paragraph(vec![piece("John", "20")]);
        assert_eq!(kinds(&old, &old), []);
        assert_eq!(kinds(&old, &paragraph(vec![piece("Doe", "20")])), [kw::TEXT_CONTENT_TEXT]);
        assert_eq!(kinds(&old, &paragraph(vec![piece("John", "21")])), [kw::TEXT_CONTENT_ATTRIBUTE]);
        assert_eq!(kinds(&old, &paragraph(vec![])), [kw::TEXT_CONTENT_STRUCTURE]);
        assert_eq!(get_diff_attrs(&old, &paragraph(vec![piece("Doe", "21")])).unwrap(), [kw::FONT_SIZE]);
    }

    #[test]
    fn nothing_the_default_and_a_close_number_are_the_same() {
        let same: [(Value, Value); 5] = [
            (Value::Nil, "14".into()),
            ("".into(), 14.0.into()),
            (Value::vector(vec![]), Value::Nil),
            ("20".into(), "20.0005".into()),
            (20.0.into(), "20px".into()),
        ];
        for (a, b) in same {
            assert_eq!(kinds(&piece("John", a), &piece("John", b)), []);
        }
        assert_eq!(kinds(&piece("John", "20"), &piece("John", "20.002")), [kw::TEXT_CONTENT_ATTRIBUTE]);
    }

    #[test]
    fn another_number_of_children_forgets_what_was_found_before() {
        let node = |size: &str, children: Vec<Value>, first: bool| {
            let (size, children) = ((kw::FONT_SIZE, size.into()), (kw::CHILDREN, Value::vector(children)));
            Value::map(if first { [size, children] } else { [children, size] })
        };
        let all = |first: bool| kinds(&node("20", vec![], first), &node("30", vec![Value::Nil], first));
        assert_eq!(all(true), [kw::TEXT_CONTENT_STRUCTURE]);
        assert_eq!(all(false), [kw::TEXT_CONTENT_ATTRIBUTE, kw::TEXT_CONTENT_STRUCTURE]);
    }
}
