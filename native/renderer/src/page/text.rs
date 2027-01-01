// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What a text says and with which letters, as `app.common.render-wasm.text-content` writes it, with the variant of each font that the page of Penpot
//! takes (`normalize-span-font`). The colours are not given.

use anyhow::Result;
use penpot_sync_engine::cljs::{Keyword, Uuid, hash, kw};
use penpot_sync_engine::value::Value;

use super::attributes::{number_in, parse_float};
use super::bytes::Bytes;
use super::codes;
use crate::fonts::Catalog;
use crate::renderer::Renderer;

const FONT_SIZE: f64 = 14.0;
const LINE_HEIGHT: f64 = 1.2;
/// Each piece has room for eight fills of 160 bytes, also when it has none.
const FILLS_ROOM: usize = 8 * 160;

/// The text of the layer that the renderer is using. `None` is a text that nobody has written yet.
pub fn give(renderer: &mut Renderer, content: &Value, catalog: &Catalog) -> Result<()> {
    renderer.call("clear_shape_text", &[])?;
    let align = codes::VERTICAL_ALIGN.of(&content.get(Keyword::new("vertical-align")));
    renderer.call("set_shape_vertical_align", &[align.into()])?;
    for paragraph in paragraphs(content) {
        if let Some(bytes) = write_paragraph(&paragraph, catalog) {
            renderer.give(&bytes)?;
            renderer.call("set_shape_text_content", &[])?;
        }
    }
    renderer.call("update_shape_text_layout", &[]).map(drop)
}

pub fn paragraphs(content: &Value) -> Vec<Value> {
    let set = content.get(kw::CHILDREN).items().and_then(|sets| sets.first().cloned());
    set.map_or_else(Vec::new, |set| children(&set))
}

pub fn children(node: &Value) -> Vec<Value> {
    node.get(kw::CHILDREN).items().unwrap_or_default().to_vec()
}

pub fn words(span: &Value) -> Value {
    span.get(kw::TEXT)
}

fn write_paragraph(paragraph: &Value, catalog: &Catalog) -> Option<Vec<u8>> {
    let spans = children(paragraph);
    if spans.is_empty() {
        return None;
    }
    let mut out = Bytes::default();
    let line_height = number_in(&paragraph.get(kw::LINE_HEIGHT), LINE_HEIGHT);
    out.u32(spans.len() as u32)
        .u8(codes::TEXT_ALIGN.of(&paragraph.get(kw::TEXT_ALIGN)))
        .u8(codes::TEXT_DIRECTION.of(&paragraph.get(kw::TEXT_DIRECTION)))
        .u8(codes::TEXT_DECORATION.of(&paragraph.get(kw::TEXT_DECORATION)))
        .u8(codes::TEXT_TRANSFORM.of(&paragraph.get(kw::TEXT_TRANSFORM)))
        .f32(line_height)
        .f32(number_in(&paragraph.get(kw::LETTER_SPACING), 0.0));
    for span in &spans {
        write_span(&mut out, span, paragraph, line_height, catalog);
    }
    for span in &spans {
        out.0.extend(words(span).as_text().unwrap_or_default().as_bytes());
    }
    Some(out.0)
}

fn write_span(out: &mut Bytes, span: &Value, paragraph: &Value, line_height: f64, catalog: &Catalog) {
    let face = catalog.face(span, paragraph);
    let size = own_or(span, kw::FONT_SIZE, || paragraph.get(kw::FONT_SIZE));
    let family = own_or(span, kw::FONT_FAMILY, || "sourcesanspro".into());
    out.u8(face.italic.into())
        .u8(codes::TEXT_DECORATION.of(&span.get(kw::TEXT_DECORATION)))
        .u8(codes::TEXT_TRANSFORM.of(&span.get(kw::TEXT_TRANSFORM)))
        .u8(codes::TEXT_DIRECTION.of(&span.get(kw::TEXT_DIRECTION)))
        .f32(number_in(&size, FONT_SIZE))
        .f32(number_in(&span.get(kw::LINE_HEIGHT), line_height))
        .f32(number_in(&span.get(kw::LETTER_SPACING), 0.0))
        .u32(face.weight)
        .id(catalog.number(&face.font))
        .i32(family.as_text().map_or(0, hash::string))
        .id(span.get(kw::FONT_VARIANT_ID).as_uuid().unwrap_or(Uuid::ZERO))
        .i32(words(span).as_text().map_or(0, str::len) as i32)
        .i32(0)
        .zeros(FILLS_ROOM);
}

/// `(get node key other)`.
fn own_or(node: &Value, key: Keyword, other: impl FnOnce() -> Value) -> Value {
    let own = node.as_map().and_then(|map| map.find(&Value::Keyword(key)));
    own.cloned().unwrap_or_else(other)
}

/// `serialize-font-weight`.
pub fn weight(value: &Value) -> u32 {
    const NAMES: [(&str, u32); 8] = [
        ("bold", 700),
        ("black", 900),
        ("extrabold", 800),
        ("extralight", 200),
        ("light", 300),
        ("medium", 500),
        ("semibold", 600),
        ("thin", 100),
    ];
    let text = match value {
        Value::Number(number) => return *number as u32,
        Value::Text(text) => text,
        _ => return 400,
    };
    if !text.is_empty() && text.bytes().all(|c| c.is_ascii_digit()) {
        return parse_float(text).map_or(400, |number| number as u32);
    }
    NAMES.iter().find(|(name, _)| text.contains(name)).map_or(400, |(_, weight)| *weight)
}
