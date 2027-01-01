// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Walking the content of a text: `node-seq` and `transform-nodes`, with the `postwalk` that it is made of.

use std::sync::Arc;

use crate::cljs::{Keyword, kw};
use crate::refused::{Refused, Result};
use crate::value::{Map, NIL, Value};

/// `(get map :key)`, without a copy. Nil when it is not a map.
pub(crate) fn look(value: &Value, key: Keyword) -> &Value {
    value.as_map().map_or(&NIL, |map| map.get(key))
}

/// The things of `:children`, or why they cannot be walked.
pub(super) fn children(node: &Value) -> Result<&[Value]> {
    match look(node, kw::CHILDREN) {
        Value::Nil => Ok(&[]),
        Value::Vector(items) | Value::List(items) => Ok(items),
        _ => Err(Refused::new("the children of a part of a text are not a list")),
    }
}

/// The map of a part of a text, or why it is not one.
pub(super) fn map_of(node: &Value) -> Result<&Map> {
    node.as_map().ok_or_else(|| Refused::new("a part of a text is not a map"))
}

/// The entries of a map in the order of `seq`. Nil has none.
pub(super) fn entries(node: &Value) -> Result<Vec<&(Value, Value)>> {
    if node.is_nil() { Ok(Vec::new()) } else { walk_order(map_of(node)?) }
}

pub(super) fn walk_order(map: &Map) -> Result<Vec<&(Value, Value)>> {
    map.walk()
        .ok_or_else(|| Refused::new("a part of a text has a key whose place is not known"))
}

/// `node-seq`: the root and everything under it, each one before its children, but not the nil ones. Children that are not a list,
/// which Penpot cannot walk, are as none.
pub fn node_seq(root: &Value) -> Vec<&Value> {
    let mut found = Vec::new();
    let mut waiting = vec![root];
    while let Some(node) = waiting.pop() {
        if node.truthy() {
            found.push(node);
        }
        waiting.extend(children(node).unwrap_or_default().iter().rev());
    }
    found
}

/// `is-text-node?`
pub(super) fn is_text_node(node: &Value) -> bool {
    look(node, kw::TYPE).is_nil() && look(node, kw::TEXT).as_text().is_some()
}

/// `is-node?`
fn is_node(node: &Value) -> bool {
    is_text_node(node) || matches!(look(node, kw::TYPE).as_text(), Some("paragraph" | "paragraph-set" | "root"))
}

/// What is put in the place of a node. `None` leaves it as it is.
pub type Transform<'a> = dyn Fn(&Value) -> Result<Option<Value>> + 'a;

/// `transform-nodes`: each node of the content goes through `transform`, the deepest first. What does not change is shared.
pub fn transform_nodes(root: &Value, transform: &Transform) -> Result<Value> {
    Ok(walk(root, transform)?.unwrap_or_else(|| root.clone()))
}

fn walk(item: &Value, transform: &Transform) -> Result<Option<Value>> {
    match item {
        Value::Map(map) => {
            let walked = walk_map(map, transform)?;
            let now = walked.as_ref().unwrap_or(item);
            let changed = if is_node(now) { transform(now)? } else { None };
            Ok(changed.or(walked))
        }
        Value::Vector(items) => Ok(walk_items(items, transform)?.map(|items| Value::Vector(Arc::new(items)))),
        Value::List(items) => Ok(walk_items(items, transform)?.map(|items| Value::List(Arc::new(items)))),
        Value::Set(items) => match walk_items(items, transform)? {
            None => Ok(None),
            Some(_) => Err(Refused::new("a part of a text is inside of a set")),
        },
        Value::Tagged(tagged) => Err(Refused::new(format!("there is a value of the type {} inside of a text", tagged.0))),
        Value::Shape(_) => Err(Refused::new("there is a layer inside of a text")),
        // `Fills` and `PathData` are not collections for `walk`, and the records of the geometry hold only numbers.
        _ => Ok(None),
    }
}

fn walk_items(items: &[Value], transform: &Transform) -> Result<Option<Vec<Value>>> {
    let mut changed: Option<Vec<Value>> = None;
    for (at, item) in items.iter().enumerate() {
        if let Some(new) = walk(item, transform)? {
            changed.get_or_insert_with(|| items.to_vec())[at] = new;
        }
    }
    Ok(changed)
}

fn walk_map(map: &Map, transform: &Transform) -> Result<Option<Value>> {
    let mut changed: Option<Map> = None;
    for (key, value) in map.iter() {
        if matches!(key, Value::Map(_) | Value::Vector(_) | Value::List(_) | Value::Set(_)) {
            return Err(Refused::new("a map inside of a text has a collection as a key"));
        }
        if let Some(new) = walk(value, transform)? {
            changed.get_or_insert_with(|| map.clone()).insert(key.clone(), new);
        }
    }
    Ok(changed.map(|map| Value::Map(Arc::new(map))))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(text: &str) -> Value {
        Value::map([(kw::TEXT, text.into())])
    }

    fn content(children: Vec<Value>) -> Value {
        Value::map([(kw::TYPE, "root".into()), (kw::CHILDREN, Value::vector(children))])
    }

    #[test]
    fn nodes_come_before_their_children() {
        let paragraph = Value::map([(kw::CHILDREN, Value::vector(vec![piece("John"), piece("Doe")]))]);
        let root = content(vec![paragraph.clone(), piece("end")]);
        assert_eq!(node_seq(&root), [&root, &paragraph, &piece("John"), &piece("Doe"), &piece("end")]);
        assert!(node_seq(&NIL).is_empty());
    }

    #[test]
    fn only_nodes_are_transformed() {
        let other = Value::map([(kw::TYPE, "other".into()), (kw::TEXT, "same".into())]);
        let root = content(vec![piece("old"), other.clone()]);
        let new = |node: &Value| Ok(is_text_node(node).then(|| piece("new")));
        assert_eq!(transform_nodes(&root, &new).unwrap(), content(vec![piece("new"), other]));
    }

    #[test]
    fn what_is_not_known_is_refused() {
        let tagged = Value::Tagged(Arc::new(("ordered-map".into(), Value::vector(vec![]))));
        let refused = transform_nodes(&content(vec![tagged]), &|_| Ok(None)).unwrap_err();
        assert_eq!(refused.0, "there is a value of the type ordered-map inside of a text");
    }
}
