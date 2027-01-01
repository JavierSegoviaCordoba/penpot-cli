// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The attributes of the parts of a text: whether all have the same ones, and copying them, or the texts, from a content to another.

use std::sync::Arc;

use super::equal::equal;
use super::tree::{children, entries, look, map_of};
use crate::cljs::kw;
use crate::refused::{Refused, Result};
use crate::value::{Map, Value};

/// `(dissoc item :text :type :key :children)`.
fn own_attrs(item: &Value) -> Result<Value> {
    if item.is_nil() {
        return Ok(Value::Nil);
    }
    let mut attrs = map_of(item)?.clone();
    for key in [kw::TEXT, kw::TYPE, kw::KEY, kw::CHILDREN] {
        attrs.remove(&key.into());
    }
    Ok(Value::Map(Arc::new(attrs)))
}

/// `equal-attrs?`: whether everything under `content` has no attributes or exactly `attrs`. The ones of `content` itself do not count.
pub fn equal_attrs(content: &Value, attrs: &Value) -> Result<bool> {
    own_attrs(content)?;
    children_have(content, attrs)
}

fn children_have(item: &Value, attrs: &Value) -> Result<bool> {
    for child in children(item)? {
        let own = own_attrs(child)?;
        let same = own.as_map().is_none_or(Map::is_empty) || equal(attrs, &own)?;
        if !same || !children_have(child, attrs)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// `get-first-paragraph-text-attrs`: the ones of the first thing of the first child. Nil when there is none.
pub fn get_first_paragraph_text_attrs(content: &Value) -> Result<Value> {
    // `get` of a list, which is not a vector, is nil whatever the place.
    let first = |node: &Value| match look(node, kw::CHILDREN) {
        Value::Vector(items) => items.first().cloned().unwrap_or_default(),
        _ => Value::Nil,
    };
    own_attrs(&first(&first(content)))
}

/// `copy-text-keys`: `destiny` with the texts of `origin`. They have to have the same structure.
pub fn copy_text_keys(origin: &Value, destiny: &Value) -> Result<Value> {
    match origin {
        Value::Map(_) => {}
        Value::Shape(_) | Value::Tagged(_) | Value::Point(_) | Value::Matrix(_) | Value::Rect(_) => {
            return Err(Refused::new("a part of a text is not a plain map"));
        }
        _ => return Ok(Value::Nil),
    }
    let mut copy = Map::default();
    for (key, value) in entries(destiny)? {
        let new = match key.as_keyword() {
            Some(kw::KEY) => continue,
            Some(kw::TEXT) => look(origin, kw::TEXT).clone(),
            Some(kw::CHILDREN) => {
                let pairs = children(origin)?.iter().zip(children(destiny)?);
                Value::vector(pairs.map(|(origin, destiny)| copy_text_keys(origin, destiny)).collect::<Result<_>>()?)
            }
            _ => value.clone(),
        };
        copy.insert(key.clone(), new);
    }
    Ok(Value::Map(Arc::new(copy)))
}

/// `copy-attrs-keys`: the content with the values of `attrs` in every part of it that has those attributes already.
pub fn copy_attrs_keys(content: &Value, attrs: &Value) -> Result<Value> {
    let known = if attrs.is_nil() { None } else { Some(map_of(attrs)?) };
    let mut copy = Map::default();
    for (key, value) in entries(content)? {
        let new = if key.as_keyword() == Some(kw::CHILDREN) {
            let children = children(content)?.iter();
            Value::vector(children.map(|child| copy_attrs_keys(child, attrs)).collect::<Result<_>>()?)
        } else {
            known.and_then(|attrs| attrs.find(key)).unwrap_or(value).clone()
        };
        copy.insert(key.clone(), new);
    }
    Ok(Value::Map(Arc::new(copy)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value::NIL;

    fn piece(text: &str, size: &str) -> Value {
        Value::map([(kw::TEXT, text.into()), (kw::FONT_SIZE, size.into())])
    }

    fn content(pieces: Vec<Value>) -> Value {
        let paragraph = Value::map([(kw::TYPE, "paragraph".into()), (kw::CHILDREN, Value::vector(pieces))]);
        let set = Value::map([(kw::TYPE, "paragraph-set".into()), (kw::CHILDREN, Value::vector(vec![paragraph]))]);
        Value::map([(kw::TYPE, "root".into()), (kw::CHILDREN, Value::vector(vec![set]))])
    }

    #[test]
    fn a_style_of_all_the_parts() {
        let size = |size: &str| Value::map([(kw::FONT_SIZE, size.into())]);
        let uniform = content(vec![piece("John", "14"), piece("Doe", "14")]);
        assert!(equal_attrs(&uniform, &size("14")).unwrap());
        assert!(!equal_attrs(&uniform, &size("15")).unwrap());
        assert!(!equal_attrs(&content(vec![piece("John", "14"), piece("Doe", "15")]), &size("14")).unwrap());
        assert!(equal_attrs(&NIL, &NIL).unwrap());
    }

    #[test]
    fn the_first_attributes_are_the_ones_of_the_first_paragraph() {
        let content = content(vec![piece("John", "14")]);
        assert_eq!(get_first_paragraph_text_attrs(&content).unwrap(), Value::map([]));
        assert!(get_first_paragraph_text_attrs(&Value::map([])).unwrap().is_nil());
    }

    #[test]
    fn texts_and_attributes_go_from_a_content_to_another() {
        let (ours, theirs) = (content(vec![piece("John", "14")]), content(vec![piece("Doe", "20")]));
        assert_eq!(copy_text_keys(&ours, &theirs).unwrap(), content(vec![piece("John", "20")]));
        let attrs = Value::map([(kw::FONT_SIZE, "30".into()), (kw::FONT_ID, "new".into())]);
        assert_eq!(copy_attrs_keys(&ours, &attrs).unwrap(), content(vec![piece("John", "30")]));
        assert!(copy_text_keys(&NIL, &theirs).unwrap().is_nil());
    }
}
