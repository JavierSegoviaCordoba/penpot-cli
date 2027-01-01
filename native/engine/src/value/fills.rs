// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `app.common.types.fills.impl/Fills`. Penpot keeps the fills as bytes, where a colour has 8 bits a channel and a number 32,
//! and compares those bytes. Here is the same content with names: equal when the bytes are equal.

use super::Value;
use crate::cljs::{Uuid, js, kw};

#[derive(Clone, Debug, PartialEq)]
pub struct Fills(pub Vec<Fill>);

#[derive(Clone, Debug, PartialEq)]
pub struct Fill {
    pub paint: Paint,
    /// The file and the id of the colour of a library.
    pub reference: Option<(Uuid, Uuid)>,
    /// The code of the kind of picture that the metadata says.
    pub mtype: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Paint {
    /// Alpha, red, green, blue.
    Solid(u32),
    Gradient(Gradient),
    Image(Image),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Gradient {
    pub linear: bool,
    /// The start, the end and the width.
    pub shape: [Float; 5],
    pub alpha: u8,
    pub stops: Vec<Stop>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stop {
    pub color: u32,
    pub offset: Float,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub id: Uuid,
    pub alpha: u8,
    pub keep_ratio: bool,
    pub mtype: u8,
    pub size: [i32; 2],
    pub transform: Option<[Float; 4]>,
}

/// A number of 32 bits, equal to another when its bits are.
#[derive(Clone, Copy, Debug)]
pub struct Float(pub f32);

impl PartialEq for Float {
    fn eq(&self, other: &Self) -> bool {
        self.0.to_bits() == other.0.to_bits()
    }
}

impl From<Float> for Value {
    fn from(value: Float) -> Self {
        Self::Number(f64::from(value.0))
    }
}

const MTYPES: [&str; 5] = ["image/jpeg", "image/png", "image/gif", "image/webp", "image/svg+xml"];

/// `encode-mtype`.
pub fn encode_mtype(mtype: &Value) -> u8 {
    let place = MTYPES.iter().position(|known| mtype.as_text() == Some(known));
    place.map_or(0, |at| at as u8 + 1)
}

/// `decode-mtype`.
fn decode_mtype(code: u8) -> Value {
    let known = usize::from(code).checked_sub(1).and_then(|at| MTYPES.get(at));
    known.map_or(Value::Nil, |name| Value::text(name))
}

/// `get-color-hex`.
fn color_hex(rgba: u32) -> Value {
    Value::text(&format!("#{:06x}", rgba & 0x00ff_ffff))
}

/// `get-color-alpha`.
fn alpha(code: u8) -> Value {
    Value::Number(js::precision(f64::from(code) / 255.0, 2))
}

impl Fills {
    /// `vec`: every fill as a map, which is how they are written.
    pub fn to_plain(&self) -> Value {
        Value::vector(self.0.iter().map(Fill::to_plain).collect())
    }
}

impl Fill {
    /// `read-fill`.
    pub fn to_plain(&self) -> Value {
        let mut fill = match &self.paint {
            Paint::Solid(rgba) => vec![(kw::FILL_COLOR, color_hex(*rgba)), (kw::FILL_OPACITY, alpha((rgba >> 24) as u8))],
            Paint::Gradient(gradient) => vec![(kw::FILL_OPACITY, alpha(gradient.alpha)), (kw::FILL_COLOR_GRADIENT, gradient.to_plain())],
            Paint::Image(image) => vec![(kw::FILL_OPACITY, alpha(image.alpha)), (kw::FILL_IMAGE, image.to_plain(self.mtype))],
        };
        if let Some((file, id)) = self.reference {
            fill.push((kw::FILL_COLOR_REF_ID, id.into()));
            fill.push((kw::FILL_COLOR_REF_FILE, file.into()));
        }
        Value::map(fill)
    }
}

impl Gradient {
    fn to_plain(&self) -> Value {
        let [start_x, start_y, end_x, end_y, width] = self.shape;
        Value::map([
            (kw::START_X, start_x.into()),
            (kw::START_Y, start_y.into()),
            (kw::END_X, end_x.into()),
            (kw::END_Y, end_y.into()),
            (kw::WIDTH, width.into()),
            (kw::STOPS, Value::vector(self.stops.iter().map(Stop::to_plain).collect())),
            (kw::TYPE, if self.linear { kw::LINEAR } else { kw::RADIAL }.into()),
        ])
    }
}

impl Stop {
    /// `read-stop`.
    fn to_plain(&self) -> Value {
        Value::map([
            (kw::COLOR, color_hex(self.color)),
            (kw::OPACITY, alpha((self.color >> 24) as u8)),
            (kw::OFFSET, js::precision(f64::from(self.offset.0), 2).into()),
        ])
    }
}

impl Image {
    fn to_plain(&self, mtype: u8) -> Value {
        let mut image = vec![
            (kw::ID, self.id.into()),
            (kw::WIDTH, f64::from(self.size[0]).into()),
            (kw::HEIGHT, f64::from(self.size[1]).into()),
            (kw::MTYPE, decode_mtype(mtype)),
            (kw::KEEP_ASPECT_RATIO, self.keep_ratio.into()),
            (kw::NAME, "sample".into()),
        ];
        if let Some([x, y, width, height]) = self.transform {
            let transform = [
                (kw::X, x.into()),
                (kw::Y, y.into()),
                (kw::WIDTH, width.into()),
                (kw::HEIGHT, height.into()),
            ];
            image.push((kw::TRANSFORM, Value::map(transform)));
        }
        Value::map(image)
    }
}
