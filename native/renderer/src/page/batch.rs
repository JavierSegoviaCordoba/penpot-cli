// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Many layers at once, as `app.common.render-wasm.api.upload` writes them for `_set_shapes_batch`. Only what decides where things go: fills,
//! strokes, shadows, blurs, the opacity and the blend mode are not given, as nothing is painted.

use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::value::{Matrix, Shape, Value};

use super::attributes::{number, number_or};
use super::bytes::Bytes;
use super::codes;

const CHILDREN: u32 = 0x01;
const MASKED: u32 = 0x10;
const BOOL_TYPE: u32 = 0x20;
const GROW_TYPE: u32 = 0x40;
const LAYOUT_ITEM: u32 = 0x80;
const FLEX: u32 = 0x100;

const CLIP_CONTENT: u8 = 0x01;
const HIDDEN: u8 = 0x02;
const HIDE_FILL_ON_EXPORT: u8 = 0x04;

const NORMAL_BLEND: u8 = 3;

pub fn write(layers: &[&Shape]) -> Vec<u8> {
    let mut out = Bytes::default();
    out.u32(layers.len() as u32);
    for layer in layers {
        let start = out.0.len();
        out.u32(0);
        write_layer(&mut out, layer);
        let size = (out.0.len() - start - 4) as u32;
        out.0[start..start + 4].copy_from_slice(&size.to_le_bytes());
    }
    out.0
}

fn write_layer(out: &mut Bytes, layer: &Shape) {
    let kind = layer.kind();
    let when = |wanted, key| if kind == Some(wanted) { layer.get(key) } else { Value::Nil };
    let (bool_type, grow_type) = (when(kw::BOOL, kw::BOOL_TYPE), when(kw::TEXT, kw::GROW_TYPE));
    let group = kind == Some(kw::GROUP);
    let flex = kind == Some(kw::FRAME) && layer.get(kw::LAYOUT).as_keyword() == Some(kw::FLEX);

    write_base(out, layer);
    let sections = [
        (true, CHILDREN),
        (group, MASKED),
        (!bool_type.is_nil(), BOOL_TYPE),
        (!grow_type.is_nil(), GROW_TYPE),
        (true, LAYOUT_ITEM),
        (flex, FLEX),
    ];
    out.u32(sections.iter().filter(|(there, _)| *there).map(|(_, section)| section).sum());

    out.u32(layer.children().len() as u32);
    for child in layer.children() {
        out.id(*child);
    }
    if group {
        out.u32(layer.has(kw::MASKED_GROUP).into());
    }
    if !bool_type.is_nil() {
        out.u32(codes::BOOL.of(&bool_type).into());
    }
    if !grow_type.is_nil() {
        out.u32(codes::GROW.of(&grow_type).into());
    }
    if flex {
        write_flex(out, layer);
    }
    write_layout_item(out, layer);
}

fn write_base(out: &mut Bytes, layer: &Shape) {
    let clips = layer.kind() == Some(kw::FRAME) && !layer.has(kw::SHOW_CONTENT);
    let flags = [
        (clips, CLIP_CONTENT),
        (layer.has(kw::HIDDEN), HIDDEN),
        (layer.has(kw::HIDE_FILL_ON_EXPORT), HIDE_FILL_ON_EXPORT),
    ];
    let transform = layer.get(kw::TRANSFORM).as_matrix().unwrap_or(Matrix::UNIT);
    let sides = layer.selrect().map_or([0.0; 4], |rect| [rect.x1, rect.y1, rect.x2, rect.y2]);

    out.id(layer.id()).id(layer.parent_id().unwrap_or(Uuid::ZERO));
    out.u8(codes::SHAPE.of(&layer.get(kw::TYPE)))
        .u8(flags.iter().filter(|(on, _)| *on).map(|(_, flag)| flag).sum())
        .u8(NORMAL_BLEND)
        .u8(codes::CONSTRAINT_H.of(&layer.get(kw::CONSTRAINTS_H)))
        .u8(codes::CONSTRAINT_V.of(&layer.get(kw::CONSTRAINTS_V)))
        .zeros(3);
    out.f32(1.0).f32(number(&layer.get(kw::ROTATION))).matrix(&transform).floats(sides);
    out.floats([kw::R1, kw::R2, kw::R3, kw::R4].map(|corner| number(&layer.get(corner))));
}

fn write_flex(out: &mut Bytes, layer: &Shape) {
    out.u8(codes::FLEX_DIRECTION.of(&layer.get(kw::LAYOUT_FLEX_DIR)))
        .u8(codes::ALIGN_ITEMS.of(&layer.get(kw::LAYOUT_ALIGN_ITEMS)))
        .u8(codes::ALIGN_CONTENT.of(&layer.get(kw::LAYOUT_ALIGN_CONTENT)))
        .u8(codes::JUSTIFY_ITEMS.of(&layer.get(kw::LAYOUT_JUSTIFY_ITEMS)))
        .u8(codes::JUSTIFY_CONTENT.of(&layer.get(kw::LAYOUT_JUSTIFY_CONTENT)))
        .u8(codes::WRAP.of(&layer.get(kw::LAYOUT_WRAP_TYPE)))
        .zeros(2);
    out.floats(gaps(layer)).floats(padding(layer));
}

/// The one between rows and the one between columns.
pub fn gaps(layer: &Shape) -> [f64; 2] {
    let gap = layer.get(kw::LAYOUT_GAP);
    [kw::ROW_GAP, kw::COLUMN_GAP].map(|key| number_or(&gap, key, 0.0))
}

/// Top, right, bottom and left.
pub fn padding(layer: &Shape) -> [f64; 4] {
    let padding = layer.get(kw::LAYOUT_PADDING);
    [kw::P1, kw::P2, kw::P3, kw::P4].map(|side| number_or(&padding, side, 0.0))
}

fn write_layout_item(out: &mut Bytes, layer: &Shape) {
    let margin = layer.get(kw::LAYOUT_ITEM_MARGIN);
    out.floats([kw::M1, kw::M2, kw::M3, kw::M4].map(|side| number_or(&margin, side, 0.0)));
    let limits = [kw::LAYOUT_ITEM_MAX_H, kw::LAYOUT_ITEM_MIN_H, kw::LAYOUT_ITEM_MAX_W, kw::LAYOUT_ITEM_MIN_W].map(|key| layer.get(key));
    let given = limits.iter().enumerate().map(|(bit, limit)| u8::from(!limit.is_nil()) << bit);
    out.u8(codes::SIZING.of(&layer.get(kw::LAYOUT_ITEM_H_SIZING)))
        .u8(codes::SIZING.of(&layer.get(kw::LAYOUT_ITEM_V_SIZING)))
        .u8(given.sum::<u8>() | u8::from(layer.has(kw::LAYOUT_ITEM_ABSOLUTE)) << 4)
        .u8(codes::ALIGN_SELF.of(&layer.get(kw::LAYOUT_ITEM_ALIGN_SELF)));
    out.floats(limits.iter().map(number));
    out.i32(number(&layer.get(kw::LAYOUT_ITEM_Z_INDEX)) as i32);
}
