// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What an operation asks of a layer, and of one that is new: `tidy`, `set` and `place` of `ops.js` of penpot-cli.

use serde::de::{DeserializeOwned, Error};
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value as Json};

/// The values of a layer.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Set {
    /// Nothing in a layer that is new.
    #[serde(default)]
    pub id: String,
    /// The name of each token, and the attributes that it gives: one, or a list.
    #[serde(default)]
    pub tokens: Map<String, Json>,
    pub name: Option<String>,
    pub hidden: Option<bool>,
    pub opacity: Option<f64>,
    pub blocked: Option<bool>,
    pub proportion_lock: Option<bool>,
    pub blend_mode: Option<String>,
    pub fixed_when_scrolling: Option<bool>,
    /// A number, or nothing to take it away.
    #[serde(default, deserialize_with = "said")]
    pub blur: Option<Json>,
    #[serde(default, deserialize_with = "said")]
    pub background_blur: Option<Json>,
    /// The attributes that have no token from now on.
    #[serde(default)]
    pub drop_tokens: Vec<String>,
    pub fills: Option<Vec<Json>>,
    pub strokes: Option<Vec<Json>>,
    pub shadows: Option<Vec<Json>>,
    /// One number, or four.
    pub corners: Option<Json>,
    pub clip: Option<bool>,
    pub constraints: Option<Constraints>,
    /// As Penpot keeps it: `layout-item-h-sizing` and the others.
    pub layout: Option<Map<String, Json>>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    /// The place in the page, and in the board where it is.
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub parent_x: Option<f64>,
    pub parent_y: Option<f64>,
    pub text: Option<String>,
    pub grow_type: Option<String>,
    pub vertical_align: Option<String>,
    pub font_family: Option<String>,
    pub font_weight: Option<Json>,
    pub font_style: Option<String>,
    pub font_size: Option<Json>,
    pub align: Option<String>,
    pub line_height: Option<Json>,
    pub letter_spacing: Option<Json>,
    pub text_transform: Option<String>,
    pub text_decoration: Option<String>,
    pub direction: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Constraints {
    pub h: Option<String>,
    pub v: Option<String>,
}

impl Set {
    pub(crate) fn has_place(&self) -> bool {
        [self.x, self.y, self.parent_x, self.parent_y].iter().any(Option::is_some)
    }

    /// The first value that only a text has.
    pub(crate) fn of_a_text(&self) -> Option<&'static str> {
        let all = [
            ("text", self.text.is_some()),
            ("growType", self.grow_type.is_some()),
            ("fontFamily", self.font_family.is_some()),
            ("fontWeight", self.font_weight.is_some()),
            ("fontStyle", self.font_style.is_some()),
            ("fontSize", self.font_size.is_some()),
            ("align", self.align.is_some()),
            ("lineHeight", self.line_height.is_some()),
            ("letterSpacing", self.letter_spacing.is_some()),
            ("textTransform", self.text_transform.is_some()),
            ("textDecoration", self.text_decoration.is_some()),
            ("direction", self.direction.is_some()),
            ("verticalAlign", self.vertical_align.is_some()),
        ];
        all.into_iter().find(|(_, given)| *given).map(|(name, _)| name)
    }

    pub(crate) fn says_nothing(&self) -> bool {
        let given = [
            self.name.is_some(),
            self.hidden.is_some(),
            self.opacity.is_some(),
            self.blocked.is_some(),
            self.proportion_lock.is_some(),
            self.blend_mode.is_some(),
            self.fixed_when_scrolling.is_some(),
            self.blur.is_some(),
            self.background_blur.is_some(),
            !self.drop_tokens.is_empty(),
            self.fills.is_some(),
            self.strokes.is_some(),
            self.shadows.is_some(),
            self.corners.is_some(),
            self.clip.is_some(),
            self.constraints.is_some(),
            self.layout.is_some(),
            self.width.or(self.height).is_some(),
            self.has_place(),
            self.of_a_text().is_some(),
            !self.tokens.is_empty(),
        ];
        !given.contains(&true)
    }
}

/// A null that somebody writes is not the same as saying nothing.
fn said<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Json>, D::Error> {
    Json::deserialize(from).map(Some)
}

/// Where a new layer goes, and its name for the operations that come after it.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Place {
    #[serde(rename = "as")]
    pub as_name: Option<String>,
    pub to: Option<String>,
    pub page: Option<String>,
    /// The place among the layers of the board, from the first one of the list that a person sees.
    pub index: Option<usize>,
    pub row: Option<usize>,
    pub column: Option<usize>,
}

const PLACE: [&str; 6] = ["as", "to", "page", "index", "row", "column"];

/// What only one kind of new layer has.
pub trait Own: DeserializeOwned {
    const KEYS: &[&str];
}

/// A new layer: what it is, where it goes and its values.
#[derive(Clone, Debug)]
pub struct New<T> {
    pub own: T,
    pub place: Place,
    pub set: Set,
}

impl<'de, T: Own> Deserialize<'de> for New<T> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let mut all = tidy(Map::deserialize(from)?);
        let own = take(&mut all, T::KEYS).map_err(D::Error::custom)?;
        let place = take(&mut all, &PLACE).map_err(D::Error::custom)?;
        let set: Set = serde_json::from_value(Json::Object(all)).map_err(D::Error::custom)?;
        if !set.id.is_empty() {
            return Err(D::Error::custom("a new layer has no id yet"));
        }
        Ok(Self { own, place, set })
    }
}

fn take<T: DeserializeOwned>(all: &mut Map<String, Json>, keys: &[&str]) -> serde_json::Result<T> {
    let taken = keys.iter().filter_map(|key| all.remove_entry(*key)).collect();
    serde_json::from_value(Json::Object(taken))
}

/// The names of a job can have dashes: `font-size` is `fontSize`.
pub fn tidy(all: Map<String, Json>) -> Map<String, Json> {
    all.into_iter().map(|(name, value)| (camel(&name), value)).collect()
}

fn camel(name: &str) -> String {
    let mut pieces = name.split('-');
    let first = pieces.next().unwrap_or_default().to_owned();
    pieces.fold(first, |mut name, piece| {
        let mut letters = piece.chars();
        name.extend(letters.next().map(|first| first.to_ascii_uppercase()));
        name.push_str(letters.as_str());
        name
    })
}

/// For the operation `set`.
pub fn tidy_set<'de, D: Deserializer<'de>>(from: D) -> Result<Box<Set>, D::Error> {
    let set: Set = serde_json::from_value(Json::Object(tidy(Map::deserialize(from)?))).map_err(D::Error::custom)?;
    if set.id.is_empty() {
        return Err(D::Error::custom("say the id of the layer"));
    }
    Ok(Box::new(set))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Deserialize)]
    struct Words {
        text: String,
    }

    impl Own for Words {
        const KEYS: &[&str] = &["text"];
    }

    #[test]
    fn a_new_layer_is_told_apart_from_its_place_and_its_values() {
        let json = serde_json::json!({"text": "John Doe", "to": "$board", "as": "$name", "font-size": "12", "parentX": 4});
        let new: New<Words> = serde_json::from_value(json).unwrap();
        assert_eq!(new.own.text, "John Doe");
        assert_eq!(new.place.to.as_deref(), Some("$board"));
        assert!(new.set.of_a_text().is_some());
        assert_eq!((new.set.parent_x, new.set.font_size), (Some(4.0), Some("12".into())));
    }

    #[test]
    fn what_nobody_knows_is_an_error() {
        let json = serde_json::json!({"text": "John Doe", "shape": "round"});
        assert!(serde_json::from_value::<New<Words>>(json).is_err());
    }
}
