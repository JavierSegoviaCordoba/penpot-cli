// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What a text says and how: `app.common.types.text` of Penpot.

use penpot_sync_engine::cljs::{Keyword, kw};
use penpot_sync_engine::value::{Map, Value};
use penpot_tokens::fonts::{Font, Variant};

/// The style of some letters. A nil takes the attribute away.
pub type Style = Vec<(Keyword, Value)>;

/// `text-all-attrs`
const OF_A_TEXT: [&str; 17] = [
    "grow-type",
    "vertical-align",
    "text-align",
    "text-direction",
    "typography-ref-id",
    "typography-ref-file",
    "font-id",
    "font-family",
    "font-variant-id",
    "font-size",
    "font-weight",
    "font-style",
    "line-height",
    "letter-spacing",
    "text-decoration",
    "text-transform",
    "fills",
];

/// `default-text-attrs`
fn first_style() -> Map {
    let words = [
        ("font-id", "sourcesanspro"),
        ("font-family", "sourcesanspro"),
        ("font-variant-id", "regular"),
        ("font-size", "14"),
        ("font-weight", "400"),
        ("font-style", "normal"),
        ("line-height", "1.2"),
        ("letter-spacing", "0"),
        ("text-transform", "none"),
        ("text-align", "left"),
        ("text-direction", "ltr"),
        ("text-decoration", "none"),
    ];
    let mut style = Map::default();
    for (key, value) in words {
        style.set(Keyword::new(key), value);
    }
    style.set(Keyword::new("typography-ref-id"), Value::Nil);
    style.set(Keyword::new("typography-ref-file"), Value::Nil);
    style
}

/// The first style, with the black that the plugins give to a new text.
fn black_style() -> Map {
    let black = Value::map([(Keyword::new("fill-color"), "#000000".into()), (Keyword::new("fill-opacity"), 1.0.into())]);
    let mut style = first_style();
    style.set(kw::FILLS, Value::vector(vec![black]));
    style
}

fn node(mut map: Map, kind: &str, children: Vec<Value>) -> Value {
    map.set(kw::TYPE, kind);
    map.set(kw::CHILDREN, Value::vector(children));
    Value::Map(map.into())
}

/// `change-text` of a text that says nothing yet: each line is a paragraph.
pub fn content(words: &str) -> Value {
    lines(words, &black_style(), &black_style(), Map::default())
}

fn lines(words: &str, paragraph: &Map, letters: &Map, root: Map) -> Value {
    let line = |line: &str| {
        let mut span = letters.clone();
        span.set(kw::TEXT, line);
        node(paragraph.clone(), "paragraph", vec![Value::Map(span.into())])
    };
    let paragraphs = words.split('\n').map(line).collect();
    node(root, "root", vec![node(Map::default(), "paragraph-set", paragraphs)])
}

fn find(content: &Value, is: fn(&Value) -> bool) -> Option<Value> {
    if is(content) {
        return Some(content.clone());
    }
    let children = content.get(kw::CHILDREN);
    children.items()?.iter().find_map(|child| find(child, is))
}

/// `change-text`: other words, with the style of the first ones.
pub fn with_words(content: &Value, words: &str) -> Value {
    let style = |is: fn(&Value) -> bool| {
        let mut style = first_style();
        let first = find(content, is).unwrap_or_default();
        for name in OF_A_TEXT.map(Keyword::new) {
            if let Some(value) = first.as_map().and_then(|first| first.find(&name.into())) {
                style.set(name, value.clone());
            }
        }
        style
    };
    let paragraph = style(|node| node.get(kw::TYPE).as_text() == Some("paragraph"));
    let letters = style(|node| node.get(kw::TYPE).is_nil() && node.get(kw::TEXT).as_text().is_some());
    let mut root = Map::default();
    let align = content.get(Keyword::new(DOWN));
    if !align.is_nil() {
        root.set(Keyword::new(DOWN), align);
    }
    lines(words, &paragraph, &letters, root)
}

/// `content->text`
pub fn words(content: &Value) -> String {
    let set = content.get(kw::CHILDREN);
    let paragraphs = set
        .items()
        .unwrap_or_default()
        .iter()
        .flat_map(|set| set.get(kw::CHILDREN).items().unwrap_or_default().to_vec());
    let line = |paragraph: Value| {
        let spans = paragraph.get(kw::CHILDREN);
        let words = spans
            .items()
            .unwrap_or_default()
            .iter()
            .map(|span| span.get(kw::TEXT).as_text().unwrap_or_default().to_owned());
        words.collect::<String>()
    };
    paragraphs.map(line).collect::<Vec<_>>().join("\n")
}

/// The attribute of `root-attrs`.
const DOWN: &str = "vertical-align";

/// `paragraph-attrs`
fn of_a_paragraph(attribute: Keyword) -> bool {
    matches!(attribute.name(), "text-align" | "text-direction")
}

/// `update-text-attrs`, in the paragraphs and in what they have inside, and `update-paragraph-attrs`, only in the paragraphs.
pub fn with_style(content: &Value, style: &Style) -> Value {
    let Value::Map(map) = content else { return content.clone() };
    let mut map = map.as_ref().clone();
    let children = map.get(kw::CHILDREN).clone();
    if !children.is_nil() {
        let children = children.items().unwrap_or_default().iter();
        map.set(kw::CHILDREN, Value::vector(children.map(|child| with_style(child, style)).collect()));
    }
    let is_root = map.get(kw::TYPE).as_text() == Some("root");
    for (key, value) in style.iter().filter(|(key, _)| is_root && key.name() == DOWN) {
        map.set(*key, value.clone());
    }
    let is_paragraph = map.get(kw::TYPE).as_text() == Some("paragraph");
    if !map.get(kw::TEXT).is_nil() || is_paragraph {
        for (key, value) in style
            .iter()
            .filter(|(key, _)| key.name() != DOWN && (is_paragraph || !of_a_paragraph(*key)))
        {
            if value.is_nil() {
                map.remove(&(*key).into());
            } else {
                map.set(*key, value.clone());
            }
        }
    }
    Value::Map(map.into())
}

/// The value of an attribute that all the letters have.
pub fn common(content: &Value, attribute: Keyword) -> Option<Value> {
    if !content.get(kw::TEXT).is_nil() {
        return Some(content.get(attribute));
    }
    let children = content.get(kw::CHILDREN);
    let mut found = children.items()?.iter().map(|child| common(child, attribute));
    let first = found.next()??;
    found.all(|other| other.as_ref() == Some(&first)).then_some(first)
}

/// `variant-data` of the plugins.
pub fn variant_style(variant: &Variant) -> Style {
    vec![
        (Keyword::new("font-variant-id"), variant.id.as_str().into()),
        (Keyword::new("font-style"), variant.style.as_str().into()),
        (Keyword::new("font-weight"), variant.weight.as_str().into()),
    ]
}

/// `font-data` of the plugins.
pub fn font_style(font: &Font, variant: &Variant) -> Style {
    let mut style = variant_style(variant);
    style.push((Keyword::new("font-id"), font.id.as_str().into()));
    style.push((Keyword::new("font-family"), font.family.as_str().into()));
    style
}

/// `get-default-variant`
pub fn default_variant(font: &Font) -> Option<&Variant> {
    font.variants.iter().find(|variant| variant.id == "regular").or(font.variants.first())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_line_is_a_paragraph_and_takes_the_style() {
        let size = Keyword::new("font-size");
        let text = with_style(&content("John\nDoe"), &vec![(size, "12".into())]);
        let sets = text.get(kw::CHILDREN);
        let set = &sets.items().unwrap()[0];
        assert_eq!(set.get(kw::CHILDREN).items().unwrap().len(), 2);
        assert!(set.get(size).is_nil());
        assert_eq!(common(&text, size), Some("12".into()));
    }

    #[test]
    fn other_words_keep_the_first_style() {
        let (size, align) = (Keyword::new("font-size"), Keyword::new(DOWN));
        let text = with_style(&content("John"), &vec![(size, "12".into()), (align, "center".into())]);
        let text = with_words(&text, "Jane\nDoe");
        assert_eq!(words(&text), "Jane\nDoe");
        assert_eq!(common(&text, size), Some("12".into()));
        assert_eq!(text.get(align), "center".into());
    }
}
