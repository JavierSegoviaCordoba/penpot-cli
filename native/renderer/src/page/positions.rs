// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Where each line of a text is, as the page of Penpot keeps it in `:position-data`: `calculate-position-data` of `app.render-wasm.api`.

use anyhow::{Context, Result};
use penpot_sync_engine::cljs::{Keyword, js, kw};
use penpot_sync_engine::value::{Map, Shape, Value};

use super::bytes::{read_f32, word_numbers};
use super::stage::Stage;
use super::text::children;

const SIZE: usize = 36;

/// `default-text-attrs`, but the fills.
const DEFAULTS: [(&str, Option<&str>); 14] = [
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

/// What the renderer says of a piece of a line: numbers of a paragraph, of a span in it, and of letters in the span.
struct Piece {
    paragraph: usize,
    span: usize,
    start: usize,
    end: usize,
    rect: [f64; 4],
    to_the_left: bool,
}

impl Stage<'_> {
    /// The value for a text of the page, as the renderer has it now.
    pub fn text_positions(&mut self, layer: &Shape) -> Result<Value> {
        self.renderer().call("use_shape", &word_numbers(layer.id()))?;
        let at = self.renderer().call("calculate_position_data", &[])?;
        let count = self.renderer().read_count(at)?;
        let pieces: Vec<Piece> = self.renderer().read(at, 4 + count * SIZE)?[4..]
            .as_chunks::<SIZE>()
            .0
            .iter()
            .map(|one| Piece::read(one))
            .collect();
        self.renderer().call("free_bytes", &[])?;
        let content = layer.get(kw::CONTENT);
        let paragraphs = children(&content).first().map(children).unwrap_or_default();
        let mut all = Vec::with_capacity(pieces.len());
        for piece in pieces {
            let span = paragraphs
                .get(piece.paragraph)
                .map(children)
                .and_then(|spans| spans.get(piece.span).cloned());
            if let Some(span) = span.filter(|span| span.get(kw::TEXT).as_text().is_some()) {
                all.push(piece.value(&span).with_context(|| format!("the text {}", layer.id()))?);
            }
        }
        Ok(Value::vector(all))
    }
}

impl Piece {
    fn read(bytes: &[u8]) -> Self {
        let word = |at: usize| u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
        Self {
            paragraph: word(0) as usize,
            span: word(4) as usize,
            start: word(8) as usize,
            end: word(12) as usize,
            rect: [16, 20, 24, 28].map(|at| read_f32(bytes, at)),
            to_the_left: word(32) == 0,
        }
    }

    fn value(&self, span: &Value) -> Result<Value> {
        let mut map = Map::default();
        for (name, value) in DEFAULTS {
            map.set(Keyword::new(name), value.map_or(Value::Nil, Value::text));
        }
        let [x, y, width, height] = self.rect;
        for (key, number) in [(kw::X, x), (kw::Y, y + height), (kw::WIDTH, width), (kw::HEIGHT, height)] {
            map.set(key, number);
        }
        map.set(Keyword::new("direction"), Value::text(if self.to_the_left { "rtl" } else { "ltr" }));
        let own = ["font-id", "font-family", "font-weight", "text-transform", "text-decoration", "font-style"];
        for key in own.map(Keyword::new) {
            let value = span.get(key);
            if !value.is_nil() {
                map.set(key, value);
            }
        }
        for key in ["font-size", "letter-spacing"].map(Keyword::new) {
            map.set(key, Value::text(&format!("{}px", plain(&span.get(key))?)));
        }
        let fills = span.get(kw::FILLS);
        anyhow::ensure!(
            !fills.is_nil(),
            "a piece has no fills of its own, and the ones of a text by default are not written here"
        );
        map.set(kw::FILLS, fills);
        map.set(
            kw::TEXT,
            Value::text(&letters(span.get(kw::TEXT).as_text().unwrap_or_default(), self.start, self.end)),
        );
        Ok(Value::Map(map.into()))
    }
}

/// `str` of a number or a text.
fn plain(value: &Value) -> Result<String> {
    match value {
        Value::Nil => Ok(String::new()),
        Value::Text(text) => Ok(text.to_string()),
        Value::Number(number) => {
            let mut text = String::new();
            js::write_number(*number, &mut text);
            Ok(text)
        }
        other => anyhow::bail!("a size is not a number nor a text: {other:?}"),
    }
}

/// `substring` of JavaScript, that counts as UTF-16 and takes its ends in any order.
fn letters(text: &str, start: usize, end: usize) -> String {
    let all: Vec<u16> = text.encode_utf16().collect();
    let [start, end] = [start.min(end), start.max(end)].map(|at| at.min(all.len()));
    String::from_utf16_lossy(&all[start..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_as_javascript_counts_them() {
        assert_eq!(letters("a😀bc", 3, 4), "b");
        assert_eq!(letters("abc", 2, 0), "ab");
        assert_eq!(letters("abc", 1, 9), "bc");
    }
}
