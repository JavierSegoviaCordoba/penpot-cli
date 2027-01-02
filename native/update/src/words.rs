// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What a text says, and the same text with other words: `words-of` of the program and `change-text` of `app.common.types.text`.

use penpot_sync_engine::cljs::{Keyword, kw};
use penpot_sync_engine::text::node_seq;
use penpot_sync_engine::value::{Map, Value};

/// `default-text-attrs`. The two without a value are there, and say nothing.
const DEFAULT: [(&str, Option<&str>); 14] = [
    ("typography-ref-file", None),
    ("typography-ref-id", None),
    ("font-id", Some("sourcesanspro")),
    ("font-family", Some("sourcesanspro")),
    ("font-variant-id", Some("regular")),
    ("font-size", Some("14")),
    ("font-weight", Some("400")),
    ("font-style", Some("normal")),
    ("line-height", Some("1.2")),
    ("letter-spacing", Some("0")),
    ("text-transform", Some("none")),
    ("text-align", Some("left")),
    ("text-decoration", Some("none")),
    ("text-direction", Some("ltr")),
];

/// The other ones of `text-all-attrs`.
const MORE: [&str; 3] = ["grow-type", "vertical-align", "fills"];

fn is_paragraph(node: &Value) -> bool {
    node.get(kw::TYPE).as_text() == Some("paragraph")
}

pub fn words(content: &Value) -> String {
    let of_paragraph = |paragraph: &Value| -> String {
        let spans = paragraph.get(kw::CHILDREN);
        let spans = spans.items().unwrap_or_default().iter();
        spans.filter_map(|span| span.get(kw::TEXT).as_text().map(str::to_owned)).collect()
    };
    let nodes = node_seq(content).into_iter().filter(|node| is_paragraph(node));
    nodes.map(of_paragraph).collect::<Vec<_>>().join("\n")
}

/// The style of the first one of some parts of the text.
fn style(first: Option<&Value>) -> Map {
    let mut style = Map::default();
    for (name, value) in DEFAULT {
        style.set(Keyword::new(name), value.map_or(Value::Nil, Value::from));
    }
    let own = first.and_then(Value::as_map);
    for name in DEFAULT.iter().map(|(name, _)| *name).chain(MORE) {
        let key = Keyword::new(name);
        if let Some(value) = own.and_then(|own| own.find(&key.into())) {
            style.set(key, value.clone());
        }
    }
    style
}

fn node(mut map: Map, kind: &str, children: Vec<Value>) -> Value {
    map.set(kw::TYPE, kind);
    map.set(kw::CHILDREN, Value::vector(children));
    Value::Map(map.into())
}

/// Each line is a paragraph, with the style of the first one and of the first letters.
pub fn with_words(content: &Value, words: &str) -> Value {
    let nodes = node_seq(content);
    let is_span = |node: &&&Value| node.get(kw::TYPE).is_nil() && node.get(kw::TEXT).as_text().is_some();
    let paragraph = style(nodes.iter().find(|node| is_paragraph(node)).copied());
    let span = style(nodes.iter().find(is_span).copied());
    let line = |line: &str| {
        let mut span = span.clone();
        span.set(kw::TEXT, line);
        node(paragraph.clone(), "paragraph", vec![Value::Map(span.into())])
    };
    let set = node(Map::default(), "paragraph-set", words.split('\n').map(line).collect());
    let (align, mut root) = (Keyword::new("vertical-align"), Map::default());
    if !content.get(align).is_nil() {
        root.set(align, content.get(align));
    }
    node(root, "root", vec![set])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn other_words_have_the_style_of_the_first_ones() {
        let size = |size: &str, text: &str| Value::map([(kw::FONT_SIZE, Value::from(size)), (kw::TEXT, text.into())]);
        let paragraph = node(Map::default(), "paragraph", vec![size("20", "John "), size("30", "Doe")]);
        let content = node(Map::default(), "root", vec![node(Map::default(), "paragraph-set", vec![paragraph])]);
        assert_eq!(words(&content), "John Doe");
        let other = with_words(&content, "Jane\nRoe");
        assert_eq!(words(&other), "Jane\nRoe");
        let sizes = node_seq(&other).into_iter().filter(|node| node.get(kw::TYPE).is_nil());
        assert!(sizes.map(|span| span.get(kw::FONT_SIZE)).all(|size| size == "20".into()));
    }
}
