// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The words of a text.

use penpot_sync_engine::cljs::kw;
use penpot_sync_engine::value::{Shape, Value};

use super::{is_text, text};

/// `(tree-seq :children :children content)`.
pub fn nodes(content: &Value) -> Vec<Value> {
    fn walk(node: &Value, found: &mut Vec<Value>) {
        found.push(node.clone());
        for child in node.get(kw::CHILDREN).items().unwrap_or_default() {
            walk(child, found);
        }
    }
    let mut found = Vec::new();
    walk(content, &mut found);
    found
}

pub fn paragraphs(content: &Value) -> Vec<Value> {
    let mut found = nodes(content);
    found.retain(|node| node.get(kw::TYPE).as_text() == Some("paragraph"));
    found
}

/// What a person reads in a text, a line for each paragraph. Nil when the layer is not one.
pub fn letters(shape: &Shape) -> Option<String> {
    is_text(shape).then(|| {
        let line = |paragraph: Value| {
            let children = paragraph.get(kw::CHILDREN);
            children
                .items()
                .unwrap_or_default()
                .iter()
                .map(|child| text(&child.get(kw::TEXT)))
                .collect::<String>()
        };
        paragraphs(&shape.get(kw::CONTENT)).into_iter().map(line).collect::<Vec<_>>().join("\n")
    })
}

/// The name without what comes after an @, that is for other programs.
pub fn base_name(shape: &Shape) -> String {
    let name = text(&shape.get(kw::NAME));
    let name = name.split('@').next().unwrap_or_default();
    name.trim().to_owned()
}
