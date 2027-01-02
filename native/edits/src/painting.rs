// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The colours, the lines, the shadows, the corners and the constraints that a layer gets: what the plugins of Penpot read of them.

use anyhow::{Context, Result, bail, ensure};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw, random_id};
use penpot_sync_engine::value::{Map, Shape, Value};
use serde_json::Value as Json;

use crate::asked::{Constraints, Set};
use crate::properties::key;
use crate::session::Session;
use crate::watch::Watch;

const SIDES: [(&str, &str); 4] = [
    ("strokeWidthTop", "stroke-width-top"),
    ("strokeWidthRight", "stroke-width-right"),
    ("strokeWidthBottom", "stroke-width-bottom"),
    ("strokeWidthLeft", "stroke-width-left"),
];

/// A plain colour.
pub fn paint(color: &str) -> Value {
    Value::map([(key("fill-color"), color.into()), (key("fill-opacity"), 1.0.into())])
}

/// `parse-hex`
fn hex(value: &Json) -> Result<Value> {
    let color = value.as_str().context("a colour is a text")?.to_lowercase();
    let digits = color.strip_prefix('#').unwrap_or_default();
    ensure!(
        matches!(digits.len(), 3 | 6) && digits.chars().all(|digit| digit.is_ascii_hexdigit()),
        "a colour is like #336699"
    );
    Ok(color.as_str().into())
}

fn number(value: &Json) -> Result<Value> {
    Ok(value.as_f64().context("that is a number")?.into())
}

fn share(value: &Json) -> Result<Value> {
    let share = value.as_f64().filter(|share| (0.0..=1.0).contains(share));
    Ok(share.context("the opacity goes from 0 to 1")?.into())
}

fn one_of(value: &Json, all: &[&str]) -> Result<Value> {
    let found = value.as_str().filter(|value| all.contains(value));
    Ok(key(found.with_context(|| format!("it is one of {}", all.join(", ")))?).into())
}

fn object(value: &Json) -> Result<&serde_json::Map<String, Json>> {
    let all = value.as_object().context("it is a list of objects")?;
    ensure!(
        !all.contains_key("libraryColor"),
        "a colour of a library is not done yet: use a token, or its value"
    );
    Ok(all)
}

/// `parse-fill`
fn fill(asked: &Json) -> Result<Value> {
    if let Some(color) = asked.as_str() {
        return Ok(paint(hex(&Json::from(color))?.as_text().unwrap_or_default()));
    }
    let mut map = Map::default();
    for (name, value) in object(asked)?.iter().filter(|(_, value)| !value.is_null()) {
        match name.as_str() {
            "fillColor" => map.set(key("fill-color"), hex(value)?),
            "fillOpacity" => map.set(key("fill-opacity"), share(value)?),
            other => bail!("{other} of a colour is not done yet"),
        }
    }
    Ok(Value::Map(map.into()))
}

/// `line` of the program, `parse-stroke` and `materialize-stroke-side-widths`.
fn stroke(asked: &Json) -> Result<Value> {
    let asked = object(asked)?;
    let all = asked.get("strokeWidth").filter(|width| !width.is_null());
    let mut map = Map::default();
    for (name, value) in asked.iter().filter(|(_, value)| !value.is_null()) {
        match name.as_str() {
            "strokeColor" => map.set(key("stroke-color"), hex(value)?),
            "strokeOpacity" => map.set(key("stroke-opacity"), share(value)?),
            "strokeStyle" => map.set(key("stroke-style"), one_of(value, &["solid", "dotted", "dashed", "mixed"])?),
            "strokeAlignment" => map.set(key("stroke-alignment"), one_of(value, &["center", "inner", "outer"])?),
            "strokeWidth" | "strokeWidthType" => {}
            side if SIDES.iter().any(|(known, _)| *known == side) => {}
            other => bail!("{other} of a line is not done yet"),
        }
    }
    let width = |name: &str| asked.get(name).filter(|width| !width.is_null()).map(number).transpose();
    let whole = all.map(number).transpose()?;
    let mut given = false;
    let mut widths = Vec::new();
    for (name, side) in SIDES {
        let own = if whole.is_some() { whole.clone() } else { width(name)? };
        given |= own.is_some();
        widths.push((key(side), own.unwrap_or_else(|| 0.0.into())));
    }
    if given {
        map.set(key("stroke-width"), widths[0].1.clone());
        widths.into_iter().for_each(|(side, width)| map.set(side, width));
    }
    Ok(Value::Map(map.into()))
}

/// `parse-shadow`, with `shadow-defaults`.
fn shadow(asked: &Json) -> Result<Value> {
    let mut color = Map::default();
    color.set(key("color"), "#000000");
    color.set(key("opacity"), 0.2);
    let mut map = Map::default();
    map.set(kw::ID, random_id());
    map.set(key("style"), key("drop-shadow"));
    for (name, value) in [("offset-x", 4.0), ("offset-y", 4.0), ("blur", 4.0), ("spread", 0.0)] {
        map.set(key(name), value);
    }
    map.set(key("hidden"), false);
    for (name, value) in object(asked)?.iter().filter(|(_, value)| !value.is_null()) {
        match name.as_str() {
            "style" => map.set(key("style"), one_of(value, &["drop-shadow", "inner-shadow"])?),
            "offsetX" => map.set(key("offset-x"), number(value)?),
            "offsetY" => map.set(key("offset-y"), number(value)?),
            "blur" => map.set(key("blur"), number(value)?),
            "spread" => map.set(key("spread"), number(value)?),
            "hidden" => map.set(key("hidden"), value.as_bool().context("hidden is true or false")?),
            "color" => {
                for (name, value) in object(value)?.iter().filter(|(_, value)| !value.is_null()) {
                    match name.as_str() {
                        "color" => color.set(key("color"), hex(value)?),
                        "opacity" => color.set(key("opacity"), share(value)?),
                        other => bail!("{other} of the colour of a shadow is not done yet"),
                    }
                }
            }
            other => bail!("{other} of a shadow is not done yet"),
        }
    }
    map.set(key("color"), Value::Map(color.into()));
    Ok(Value::Map(map.into()))
}

fn list(asked: &[Json], name: &str, read: fn(&Json) -> Result<Value>) -> Result<Value> {
    let all: Result<Vec<Value>> = asked.iter().map(read).collect();
    Ok(Value::vector(all.with_context(|| name.to_owned())?))
}

pub fn fills(asked: &[Json]) -> Result<Value> {
    list(asked, "fills", fill)
}

/// `set-radius-to-single-corner` in a layer that is turned around.
fn corner(layer: &Shape, at: usize) -> Keyword {
    let turned = |name: &str| layer.get(key(name)).truthy();
    let order = match (turned("flip-x"), turned("flip-y")) {
        (true, _) => [1, 0, 3, 2],
        (false, true) => [3, 2, 1, 0],
        _ => [0, 1, 2, 3],
    };
    key(["r1", "r2", "r3", "r4"][order[at]])
}

fn corners(asked: &Json) -> Result<Vec<f64>> {
    let all = match asked {
        Json::Array(all) => all.iter().collect(),
        one => vec![one],
    };
    let numbers: Option<Vec<f64>> = all.into_iter().map(|one| one.as_f64().filter(|one| *one >= 0.0)).collect();
    let numbers = numbers.filter(|all| matches!(all.len(), 1 | 4));
    numbers.context("corners is a number or four numbers")
}

impl<W: Watch> Session<'_, W> {
    /// What comes after the colours of a layer and before its tokens, each one in a commit of its own.
    pub(crate) fn paint_layer(&mut self, id: Uuid, set: &Set) -> Result<()> {
        if let Some(strokes) = &set.strokes {
            self.write(id, kw::STROKES, list(strokes, "strokes", stroke)?)?;
        }
        if let Some(shadows) = &set.shadows {
            self.write(id, kw::SHADOW, list(shadows, "shadows", shadow)?)?;
        }
        self.blur_layer(id, set)?;
        if let Some(asked) = &set.corners {
            self.round(id, &corners(asked)?, asked.is_array())?;
        }
        if let Some(clip) = set.clip {
            let layer = self.open.now().get(id).context("the layer is not there")?;
            ensure!(layer.kind() == Some(kw::FRAME), "clip is only for boards");
            self.write(id, key("show-content"), (!clip).into())?;
        }
        if let Some(asked) = &set.constraints {
            self.tie(id, asked)?;
        }
        if let Some(opacity) = set.opacity {
            ensure!((0.0..=1.0).contains(&opacity), "opacity goes from 0 to 1");
            self.write(id, key("opacity"), opacity.into())?;
        }
        self.switch(id, set)?;
        Ok(())
    }

    fn round(&mut self, id: Uuid, corners: &[f64], one_by_one: bool) -> Result<()> {
        let layer = self.open.now().get(id).context("the layer is not there")?;
        let kind = layer.kind().map_or("", Keyword::name);
        ensure!(matches!(kind, "rect" | "frame"), "only a board or a rectangle has corners");
        ensure!(one_by_one == (corners.len() == 4), "corners is a number or four numbers");
        if !one_by_one {
            return self.update(&[id], &[], |layer, _| {
                ["r1", "r2", "r3", "r4"].iter().for_each(|name| layer.set(key(name), corners[0]));
                Ok(())
            });
        }
        for (at, radius) in corners.iter().enumerate() {
            self.update(&[id], &[], |layer, _| {
                let corner = corner(layer, at);
                layer.set(corner, *radius);
                Ok(())
            })?;
        }
        Ok(())
    }

    fn tie(&mut self, id: Uuid, asked: &Constraints) -> Result<()> {
        let across = ["left", "right", "leftright", "center", "scale"];
        let down = ["top", "bottom", "topbottom", "center", "scale"];
        for (side, asked, all) in [("constraints-h", &asked.h, across), ("constraints-v", &asked.v, down)] {
            if let Some(asked) = asked {
                ensure!(all.contains(&asked.as_str()), "{side} is one of {}", all.join(", "));
                self.write(id, key(side), key(asked).into())?;
            }
        }
        Ok(())
    }

    /// `update-shapes` of one attribute of a layer.
    pub(crate) fn write(&mut self, id: Uuid, attribute: Keyword, value: Value) -> Result<()> {
        self.update(&[id], &[], |layer, _| {
            layer.set(attribute, value.clone());
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_has_the_same_width_in_its_four_sides() {
        let line = stroke(&serde_json::json!({"strokeColor": "#AABBCC", "strokeWidth": 2, "strokeWidthTop": 5})).unwrap();
        let widths = ["stroke-width", "stroke-width-top", "stroke-width-left"].map(|name| line.get(key(name)).as_number());
        assert_eq!(widths, [Some(2.0); 3]);
        assert_eq!(line.get(key("stroke-color")).as_text(), Some("#aabbcc"));
    }

    #[test]
    fn a_shadow_keeps_what_nobody_says() {
        let shadow = shadow(&serde_json::json!({"blur": 8, "color": {"color": "#112233"}})).unwrap();
        assert_eq!(shadow.get(key("blur")).as_number(), Some(8.0));
        assert_eq!(shadow.get(key("offset-y")).as_number(), Some(4.0));
        assert_eq!(shadow.get(key("color")).get(key("opacity")).as_number(), Some(0.2));
    }

    #[test]
    fn what_is_not_known_is_an_error() {
        assert!(fills(&[serde_json::json!({"fillImage": {}})]).is_err());
        assert!(fills(&["blue".into()]).is_err());
        assert!(corners(&serde_json::json!([1, 2])).is_err());
    }
}
