// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `src/text` of the engine.

use std::sync::Arc;

use penpot_sync_engine::cljs::{Keyword, kw};
use penpot_sync_engine::refused::{Refused, Result};
use penpot_sync_engine::text;
use penpot_sync_engine::value::{Map, Value};

pub fn ask(function: &str, args: &[Value]) -> super::Answer {
    let (a, b) = (&args[0], args.get(1).unwrap_or(&Value::Nil));
    let first = text::get_first_paragraph_text_attrs;
    Some(match function {
        "node-seq" => Ok(Value::vector(text::node_seq(a).into_iter().cloned().collect())),
        "transform-nodes" => text::transform_nodes(a, &|node| count_children(node).map(Some)),
        "transform-texts" => text::transform_nodes(a, &|node| Ok(without_text(node))),
        "get-diff-type" => text::get_diff_type(a, b).map(names),
        "get-diff-attrs" => text::get_diff_attrs(a, b).map(names),
        "equal-structure?" => text::equal_structure(a, b).map(Value::from),
        "equal" => text::equal(a, b).map(Value::from),
        "copy-text-keys" => text::copy_text_keys(a, b),
        "copy-attrs-keys" => first(b).and_then(|attrs| text::copy_attrs_keys(a, &attrs)),
        "equal-attrs?" => first(b).and_then(|attrs| text::equal_attrs(a, &attrs)).map(Value::from),
        "get-first-paragraph-text-attrs" => first(a),
        _ => return None,
    })
}

fn names(keywords: Vec<Keyword>) -> Value {
    let mut names: Vec<_> = keywords.into_iter().map(Keyword::name).collect();
    names.sort_unstable();
    Value::vector(names.into_iter().map(Value::text).collect())
}

fn changed(node: &Value, change: impl Fn(&mut Map)) -> Value {
    let mut map = node.as_map().cloned().expect("a node is a map");
    change(&mut map);
    Value::Map(Arc::new(map))
}

fn count_children(node: &Value) -> Result<Value> {
    let children = node.get(kw::CHILDREN);
    let count = children.items().ok_or_else(|| Refused::new("the children cannot be counted"))?.len();
    Ok(changed(node, |map| map.set(Keyword::new("seen"), count as f64)))
}

fn without_text(node: &Value) -> Option<Value> {
    let is_text = node.get(kw::TYPE).is_nil() && node.get(kw::TEXT).as_text().is_some();
    is_text.then(|| changed(node, |map| [kw::TEXT, kw::FILLS].iter().for_each(|key| map.remove(&(*key).into()))))
}
