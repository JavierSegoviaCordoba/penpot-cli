// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The values of `set` that any layer has and that change nothing else: its blurs, how it mixes with what is under it, and its switches.

use anyhow::{Context, Result, ensure};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw, random_id};
use penpot_sync_engine::value::{Map, Value};
use serde_json::Value as Json;

use crate::asked::Set;
use crate::giving::attributes;
use crate::properties::key;
use crate::session::Session;
use crate::watch::Watch;

/// `blend-modes`
const MIXES: [&str; 16] = [
    "normal",
    "darken",
    "multiply",
    "color-burn",
    "lighten",
    "screen",
    "color-dodge",
    "overlay",
    "soft-light",
    "hard-light",
    "difference",
    "exclusion",
    "hue",
    "saturation",
    "color",
    "luminosity",
];

/// The blur of somebody who does not say how much.
const BLUR: f64 = 4.0;

/// `parse-blur`, with `blur-defaults`. Nothing takes the blur away.
fn blur(asked: &Json, kind: &str) -> Result<Option<Value>> {
    let (value, is_hidden) = match asked {
        Json::Null => return Ok(None),
        Json::Number(number) => (number.as_f64(), false),
        Json::Object(asked) => {
            let odd = asked.keys().find(|name| !["value", "hidden"].contains(&name.as_str()));
            ensure!(odd.is_none(), "a blur has value and hidden, and not {}", odd.map_or("", String::as_str));
            let value = asked.get("value").map_or(Some(BLUR), Json::as_f64);
            let hidden = asked.get("hidden").map_or(Some(false), Json::as_bool);
            (value, hidden.context("hidden of a blur is true or false")?)
        }
        _ => (None, false),
    };
    let value = value.filter(|value| *value >= 0.0).context("a blur is a number from 0")?;
    Ok(Some(Value::map([
        (kw::ID, random_id().into()),
        (kw::TYPE, key(kind).into()),
        (key("value"), value.into()),
        (kw::HIDDEN, is_hidden.into()),
    ])))
}

impl<W: Watch> Session<'_, W> {
    pub(crate) fn blur_layer(&mut self, id: Uuid, set: &Set) -> Result<()> {
        for (name, kind, asked) in [
            ("blur", "layer-blur", &set.blur),
            ("background-blur", "background-blur", &set.background_blur),
        ] {
            let Some(asked) = asked else { continue };
            match blur(asked, kind)? {
                Some(blur) => self.write(id, key(name), blur)?,
                None => self.update(&[id], &[], |layer, _| {
                    layer.remove(key(name));
                    Ok(())
                })?,
            }
        }
        Ok(())
    }

    pub(crate) fn switch(&mut self, id: Uuid, set: &Set) -> Result<()> {
        for (name, value) in [("blocked", set.blocked), ("proportion-lock", set.proportion_lock)] {
            if let Some(value) = value {
                self.write(id, key(name), value.into())?;
            }
        }
        if let Some(mix) = &set.blend_mode {
            ensure!(MIXES.contains(&mix.as_str()), "blendMode is one of {}", MIXES.join(", "));
            self.write(id, key("blend-mode"), key(mix).into())?;
        }
        if let Some(fixed) = set.fixed_when_scrolling {
            self.write(id, key("fixed-scroll"), fixed.into())?;
        }
        Ok(())
    }

    /// The tokens that some attributes do not have from now on. Their values stay.
    pub(crate) fn drop_tokens(&mut self, id: Uuid, asked: &[String]) -> Result<()> {
        if asked.is_empty() {
            return Ok(());
        }
        let dropped: Vec<Keyword> = attributes(&Json::from(asked.to_vec()))?;
        self.update(&[id], &[], |layer, _| {
            let mut left = layer.get(kw::APPLIED_TOKENS).as_map().map_or_else(Map::default, Map::clone);
            dropped.iter().for_each(|name| left.remove(&(*name).into()));
            layer.set(kw::APPLIED_TOKENS, Value::Map(left.into()));
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blur_is_a_number_or_its_parts() {
        let value = |asked: Json| blur(&asked, "layer-blur").unwrap().map(|blur| blur.get(key("value")).as_number());
        assert_eq!(value(Json::from(6)), Some(Some(6.0)));
        assert_eq!(value(serde_json::json!({"hidden": true})), Some(Some(BLUR)));
        assert_eq!(value(Json::Null), None);
        assert!(blur(&Json::from(-1), "layer-blur").is_err());
    }
}
