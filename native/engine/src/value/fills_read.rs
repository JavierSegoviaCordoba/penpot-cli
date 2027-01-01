// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `app.common.types.fills.impl/from-plain`: fills from a list of maps. What Penpot would write by accident is an error here.

use super::Value;
use super::fills::{Fill, Fills, Float, Gradient, Image, Paint, Stop, encode_mtype};
use crate::cljs::{Keyword, js, kw};

const MAX_FILLS: usize = 8;
const MAX_STOPS: usize = 16;

impl Fills {
    pub fn from_plain(fills: &Value) -> Result<Self, String> {
        let fills = fills.items().ok_or("the fills of a layer are not a list")?;
        fills.iter().take(MAX_FILLS).map(Fill::from_plain).collect::<Result<_, _>>().map(Self)
    }
}

impl Fill {
    fn from_plain(fill: &Value) -> Result<Self, String> {
        let opacity = number_or(fill, kw::FILL_OPACITY, 1.0)?;
        let (color, gradient, image) = (fill.get(kw::FILL_COLOR), fill.get(kw::FILL_COLOR_GRADIENT), fill.get(kw::FILL_IMAGE));
        let paint = if color.truthy() {
            Paint::Solid(color_code(&color, opacity)?)
        } else if gradient.truthy() {
            Paint::Gradient(Gradient::from_plain(&gradient, opacity)?)
        } else if image.truthy() {
            Paint::Image(Image::from_plain(&image, opacity)?)
        } else {
            return Err("a fill has no colour, gradient nor picture".into());
        };
        let reference = match (fill.get(kw::FILL_COLOR_REF_FILE), fill.get(kw::FILL_COLOR_REF_ID)) {
            (Value::Uuid(file), Value::Uuid(id)) => Some((file, id)),
            (Value::Nil, _) | (_, Value::Nil) => None,
            _ => return Err("the colour of a library of a fill is not an id".into()),
        };
        Ok(Self {
            paint,
            reference,
            mtype: encode_mtype(&image.get(kw::MTYPE)),
        })
    }
}

impl Gradient {
    /// `write-gradient-fill`.
    fn from_plain(gradient: &Value, opacity: f64) -> Result<Self, String> {
        let mut shape = [Float(0.0); 5];
        for (place, key) in shape.iter_mut().zip([kw::START_X, kw::START_Y, kw::END_X, kw::END_Y, kw::WIDTH]) {
            *place = float_or(gradient, key, 0.0)?;
        }
        let stops = gradient.get(kw::STOPS);
        let stops = stops.items().ok_or("the stops of a gradient are not a list")?;
        let stop = |stop: &Value| {
            let color = color_code(&stop.get(kw::COLOR), number_or(stop, kw::OPACITY, 1.0)?)?;
            Ok::<_, String>(Stop {
                color,
                offset: float_or(stop, kw::OFFSET, 0.0)?,
            })
        };
        Ok(Self {
            linear: gradient.get(kw::TYPE).as_keyword() == Some(kw::LINEAR),
            shape,
            alpha: alpha_code(opacity) as u8,
            stops: stops.iter().take(MAX_STOPS).map(stop).collect::<Result<_, _>>()?,
        })
    }
}

impl Image {
    /// `write-image-fill`.
    fn from_plain(image: &Value, opacity: f64) -> Result<Self, String> {
        let transform = image.get(kw::TRANSFORM);
        let transform = if transform.is_nil() {
            None
        } else {
            Some([
                float_or(&transform, kw::X, 0.0)?,
                float_or(&transform, kw::Y, 0.0)?,
                float_or(&transform, kw::WIDTH, 1.0)?,
                float_or(&transform, kw::HEIGHT, 1.0)?,
            ])
        };
        let side = |key| number_or(image, key, 0.0).map(js::to_int32);
        Ok(Self {
            id: image.get(kw::ID).as_uuid().ok_or("the picture of a fill has no id")?,
            alpha: alpha_code(opacity) as u8,
            keep_ratio: image.get(kw::KEEP_ASPECT_RATIO).truthy(),
            mtype: encode_mtype(&image.get(kw::MTYPE)),
            size: [side(kw::WIDTH)?, side(kw::HEIGHT)?],
            transform,
        })
    }
}

/// `hex->rgb` and `rgb->rgba`.
fn color_code(color: &Value, opacity: f64) -> Result<u32, String> {
    let color = color.as_text().ok_or("a colour is not a text")?;
    let hex: String = color.chars().skip(1).collect();
    Ok((alpha_code(opacity) << 24) | js::to_int32(js::parse_hex(&hex)) as u32)
}

fn alpha_code(opacity: f64) -> u32 {
    js::to_int32((opacity * 255.0).floor()) as u32
}

fn number_or(map: &Value, key: Keyword, otherwise: f64) -> Result<f64, String> {
    match map.get(key) {
        Value::Nil => Ok(otherwise),
        Value::Number(number) => Ok(number),
        _ => Err(format!("{key:?} of a fill is not a number")),
    }
}

fn float_or(map: &Value, key: Keyword, otherwise: f64) -> Result<Float, String> {
    number_or(map, key, otherwise).map(|number| Float(number as f32))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cljs::Uuid;

    fn plain(fill: Vec<(Keyword, Value)>) -> Value {
        Value::vector(vec![Value::map(fill)])
    }

    fn there_and_back(fill: Vec<(Keyword, Value)>) -> Value {
        Fills::from_plain(&plain(fill)).unwrap().to_plain()
    }

    #[test]
    fn a_colour_loses_what_does_not_fit_in_its_bits() {
        let fill = |opacity: f64| vec![(kw::FILL_COLOR, "#0a141e".into()), (kw::FILL_OPACITY, opacity.into())];
        assert_eq!(there_and_back(fill(1.0)), plain(fill(1.0)));
        assert_eq!(there_and_back(fill(0.5)), plain(fill(0.5)));
        assert_eq!(there_and_back(fill(0.501)), plain(fill(0.5)));
        assert_eq!(Fills::from_plain(&plain(fill(0.5))), Fills::from_plain(&plain(fill(0.501))));
        assert_eq!(there_and_back(vec![(kw::FILL_COLOR, "#0a141e".into())]), plain(fill(1.0)));
    }

    #[test]
    fn a_reference_needs_both_ids() {
        let with = |file: Value| {
            vec![
                (kw::FILL_COLOR, "#000000".into()),
                (kw::FILL_COLOR_REF_ID, Uuid::numbered(1).into()),
                (kw::FILL_COLOR_REF_FILE, file),
            ]
        };
        let both = Fills::from_plain(&plain(with(Uuid::numbered(2).into()))).unwrap();
        assert_eq!(both.0[0].reference, Some((Uuid::numbered(2), Uuid::numbered(1))));
        assert_eq!(Fills::from_plain(&plain(with(Value::Nil))).unwrap().0[0].reference, None);
    }

    #[test]
    fn a_gradient_and_a_picture() {
        let stop = Value::map([(kw::COLOR, "#ffffff".into()), (kw::OPACITY, 1.0.into()), (kw::OFFSET, 0.25.into())]);
        let gradient = Value::map([
            (kw::TYPE, kw::LINEAR.into()),
            (kw::START_X, 0.5.into()),
            (kw::START_Y, 0.0.into()),
            (kw::END_X, 0.5.into()),
            (kw::END_Y, 1.0.into()),
            (kw::WIDTH, 1.0.into()),
            (kw::STOPS, Value::vector(vec![stop])),
        ]);
        let fill = vec![(kw::FILL_OPACITY, 1.0.into()), (kw::FILL_COLOR_GRADIENT, gradient)];
        assert_eq!(there_and_back(fill.clone()), plain(fill));

        let image = Value::map([
            (kw::ID, Uuid::numbered(1).into()),
            (kw::WIDTH, 20.0.into()),
            (kw::HEIGHT, 10.0.into()),
            (kw::MTYPE, "image/png".into()),
            (kw::KEEP_ASPECT_RATIO, true.into()),
            (kw::NAME, "sample".into()),
        ]);
        let fill = vec![(kw::FILL_OPACITY, 1.0.into()), (kw::FILL_IMAGE, image)];
        assert_eq!(there_and_back(fill.clone()), plain(fill));
    }

    #[test]
    fn what_has_no_sense_is_an_error() {
        assert!(Fills::from_plain(&plain(vec![(kw::FILL_OPACITY, 1.0.into())])).is_err());
        assert!(Fills::from_plain(&plain(vec![(kw::FILL_COLOR, "#000000".into()), (kw::FILL_OPACITY, "1".into())])).is_err());
    }
}
