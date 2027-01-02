// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.
//! What a layer says of its layout, or of its place in the one of its board: `layout!` of the program, with `update-layout` and `update-layout-child`.

use anyhow::{Context, Result, bail};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::component::has_layout;
use penpot_sync_engine::grid::assign;
use penpot_sync_engine::value::{Map, Shape, Value};
use serde_json::Value as Json;

use crate::session::Session;
use crate::sizing::{fixed_child, fixed_parent};
use crate::watch::Watch;

const PLACES: &[&str] = &["start", "center", "end", "stretch", "space-between", "space-around", "space-evenly"];
const SIZINGS: &[&str] = &["fix", "fill", "auto"];
const KINDS: &[&str] = &["simple", "multiple"];

/// What each one takes.
enum Takes {
    One(&'static [&'static str]),
    Numbers(&'static [&'static str]),
    Number,
    Flag,
}

fn takes(attribute: &str) -> Option<Takes> {
    Some(match attribute {
        "layout-flex-dir" => Takes::One(&["row", "row-reverse", "column", "column-reverse"]),
        "layout-gap-type" | "layout-padding-type" | "layout-item-margin-type" => Takes::One(KINDS),
        "layout-grid-dir" => Takes::One(&["row", "column"]),
        "layout-wrap-type" => Takes::One(&["wrap", "nowrap"]),
        "layout-justify-content" | "layout-align-items" | "layout-align-content" | "layout-justify-items" | "layout-item-align-self" => {
            Takes::One(PLACES)
        }
        "layout-item-h-sizing" | "layout-item-v-sizing" => Takes::One(SIZINGS),
        "layout-gap" => Takes::Numbers(&["row-gap", "column-gap"]),
        "layout-padding" => Takes::Numbers(&["p1", "p2", "p3", "p4"]),
        "layout-item-margin" => Takes::Numbers(&["m1", "m2", "m3", "m4"]),
        "layout-item-min-w" | "layout-item-max-w" | "layout-item-min-h" | "layout-item-max-h" | "layout-item-z-index" => Takes::Number,
        "layout-item-absolute" => Takes::Flag,
        _ => return None,
    })
}

/// `kebab` of the program.
fn kebab(name: &str) -> String {
    let dashed = |letter: char| match letter.is_ascii_uppercase() {
        true => vec!['-', letter.to_ascii_lowercase()],
        false => vec![letter],
    };
    name.chars().flat_map(dashed).collect()
}

/// Only what Penpot understands: the page would keep another thing without a word, or not.
fn value(attribute: &str, asked: &Json) -> Result<Value> {
    let Some(takes) = takes(attribute) else {
        bail!("layout not supported: {attribute}");
    };
    Ok(match (takes, asked) {
        (_, Json::Null) => Value::Nil,
        (Takes::One(all), Json::String(one)) if all.contains(&one.as_str()) => Keyword::new(one).into(),
        (Takes::One(all), _) => bail!("{attribute} is {}", all.join(", ")),
        (Takes::Number, Json::Number(number)) => number.as_f64().context("that is not a number")?.into(),
        (Takes::Flag, Json::Bool(flag)) => (*flag).into(),
        (Takes::Numbers(all), Json::Object(given)) => {
            let mut map = Map::default();
            for (name, number) in given {
                if !all.contains(&name.as_str()) {
                    bail!("{attribute} takes {}", all.join(", "));
                }
                let number = number.as_f64().with_context(|| format!("{name} is a number"))?;
                map.insert(Keyword::new(name).into(), number.into());
            }
            Value::Map(map.into())
        }
        _ => bail!("{attribute} does not take that"),
    })
}

/// `patch-object`, for what goes here.
fn patch(layer: &mut Shape, given: &[(Keyword, Value)]) {
    for (attribute, value) in given {
        match value {
            Value::Nil => layer.remove(*attribute),
            Value::Map(new) => {
                let mut map = layer.get(*attribute).as_map().cloned().unwrap_or_default();
                new.iter().for_each(|(key, value)| map.insert(key.clone(), value.clone()));
                layer.set(*attribute, Value::Map(map.into()));
            }
            value => layer.set(*attribute, value.clone()),
        }
    }
}

/// `update-shape-layout`: a padding always has its four sides.
fn with_four_sides(layer: &mut Shape) {
    let Value::Map(mut padding) = layer.get(kw::LAYOUT_PADDING) else {
        return;
    };
    for side in ["p1", "p2", "p3", "p4"].map(Keyword::new) {
        if padding.get(side).is_nil() {
            std::sync::Arc::make_mut(&mut padding).insert(side.into(), 0.0.into());
        }
    }
    layer.set(kw::LAYOUT_PADDING, Value::Map(padding));
}

fn sides(given: &[(Keyword, Value)], attribute: Keyword) -> Vec<Keyword> {
    let found = given.iter().find(|(known, _)| *known == attribute);
    let map = found.and_then(|(_, value)| value.as_map());
    map.into_iter()
        .flat_map(|map| map.iter())
        .filter_map(|(side, _)| side.as_keyword())
        .collect()
}

fn fix(layer: &mut Shape, sides: Vec<Keyword>) {
    sides.into_iter().for_each(|side| layer.set(side, Keyword::new("fix")));
}

/// What a layer was asked for, and does not have.
pub fn not_taken(layer: &Shape, asked: &serde_json::Map<String, Json>) -> Option<String> {
    let same = |asked: &Json, is: &Value| match asked {
        Json::Object(given) => given
            .iter()
            .all(|(side, number)| is.get(Keyword::new(side)).as_number() == number.as_f64()),
        Json::String(one) => is.as_keyword().is_some_and(|is| is.name() == one),
        Json::Number(number) => is.as_number() == number.as_f64(),
        Json::Bool(flag) => is.truthy() == *flag,
        _ => is.is_nil(),
    };
    let mut all = asked.iter().map(|(name, asked)| (kebab(name), asked));
    all.find(|(name, asked)| !same(asked, &layer.get(Keyword::new(name))))
        .map(|(name, _)| name)
}

impl<W: Watch> Session<'_, W> {
    /// `layout!`
    pub(crate) fn arrange(&mut self, id: Uuid, asked: &serde_json::Map<String, Json>) -> Result<()> {
        let mut given = Vec::new();
        for (name, asked) in asked {
            let name = kebab(name);
            given.push((Keyword::new(&name), value(&name, asked)?));
        }
        let is_item = |(attribute, _): &(Keyword, Value)| attribute.name().starts_with("layout-item");
        let (item, own): (Vec<_>, Vec<_>) = given.into_iter().partition(is_item);
        if !own.is_empty() {
            self.arrange_board(id, &own)?;
        }
        if !item.is_empty() {
            self.together(|session| session.arrange_child(id, &item))?;
        }
        Ok(())
    }

    /// `update-layout`
    fn arrange_board(&mut self, id: Uuid, given: &[(Keyword, Value)]) -> Result<()> {
        self.update(&[id], &sides(given, kw::LAYOUT_PADDING), |layer, _| {
            patch(layer, given);
            with_four_sides(layer);
            Ok(())
        })?;
        self.lay_out_later(None, vec![id]);
        Ok(())
    }

    /// `update-layout-child`
    fn arrange_child(&mut self, id: Uuid, given: &[(Keyword, Value)]) -> Result<()> {
        let before = self.open.now().clone();
        let layer = before.get(id).context("the layer is not there")?;
        let parent = layer.parent_id().context("the layer has no board")?;
        let mut board = layer.as_ref().clone();
        patch(&mut board, given);
        self.update(&[id], &sides(given, kw::LAYOUT_ITEM_MARGIN), |layer, _| {
            patch(layer, given);
            Ok(())
        })?;
        self.update(layer.children(), &[], |child, _| {
            let fixed = fixed_child(&before, &board, child);
            fix(child, fixed);
            Ok(())
        })?;
        self.update(&[parent], &[], |parent, objects| {
            let fixed = fixed_parent(objects, parent);
            fix(parent, fixed);
            if has_layout(parent, kw::GRID) {
                assign(parent, objects)?;
            }
            Ok(())
        })?;
        self.lay_out_later(None, vec![id]);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_layout_is_what_penpot_understands() {
        assert_eq!(kebab("layoutItemHSizing"), "layout-item-h-sizing");
        assert!(value("layout-item-h-sizing", &"fill".into()).is_ok());
        assert!(value("layout-item-h-sizing", &"wide".into()).is_err());
        assert!(value("layout-gap", &serde_json::json!({"p1": 3})).is_err());
        assert!(value("width", &3.into()).is_err());
    }

    #[test]
    fn a_padding_keeps_what_nobody_says() {
        let mut layer = Shape::default();
        let padding = |json: serde_json::Value| [(kw::LAYOUT_PADDING, value("layout-padding", &json).unwrap())];
        patch(&mut layer, &padding(serde_json::json!({"p1": 3, "p2": 4})));
        patch(&mut layer, &padding(serde_json::json!({"p2": 5})));
        with_four_sides(&mut layer);
        let padding = layer.get(kw::LAYOUT_PADDING);
        let sides = ["p1", "p2", "p3", "p4"].map(|side| padding.get(Keyword::new(side)).as_number());
        assert_eq!(sides, [Some(3.0), Some(5.0), Some(0.0), Some(0.0)]);
    }
}
