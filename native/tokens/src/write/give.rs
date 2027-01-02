// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Gives a token to one layer: `apply-token` of frontend/src/app/main/data/workspace/tokens/application.cljs (Penpot 2.20.0). Penpot makes a commit
//! with the name of the token and another one with its value, so they are two functions here too.

use penpot_sync_engine::cljs::{Keyword, Uuid};
use penpot_sync_engine::component::has_any_layout;
use penpot_sync_engine::model::{Files, Objects};
use penpot_sync_engine::refused::{Refused, Result};
use penpot_sync_engine::value::{Map, Shape};

use super::action::Action;
use super::active::Active;
use super::collect::Group;
use super::edit::{from_map, map_of, put};
use super::page::Page;
use super::text::{self, PARTS};
use super::{Written, run};
use crate::library::active_tokens;
use crate::order::Attributes;

/// `typography-keys`
const LETTERS: [&str; 8] = [
    "font-family",
    "font-size",
    "font-weight",
    "letter-spacing",
    "line-height",
    "text-case",
    "text-decoration",
    "typography",
];

/// A token that goes to some attributes of a layer.
pub struct Given {
    layer: Uuid,
    token: String,
    /// The names that go away from the layer: a whole text style takes the place of its parts, and the other way round.
    replaced: Vec<Keyword>,
    group: Group,
}

/// `appliable-attributes-for-token`
fn takes(kind: &str, attribute: Keyword) -> bool {
    let of = |kinds: &[Action]| kinds.iter().any(|kind| kind.attributes().contains(&attribute));
    match kind {
        "border-radius" => of(&[Action::Radius]),
        "color" => matches!(attribute.name(), "fill" | "stroke-color"),
        "stroke-width" => of(&[Action::StrokeWidth]),
        "sizing" => of(&[Action::Dimensions, Action::Limits]),
        "spacing" => of(&[Action::Gap, Action::Padding, Action::Margin]),
        "dimensions" => of(&[
            Action::Radius,
            Action::StrokeWidth,
            Action::Dimensions,
            Action::Limits,
            Action::Gap,
            Action::Padding,
            Action::Margin,
        ]),
        "number" => attribute.name() == "line-height",
        kind => kind == attribute.name(),
    }
}

/// `any-appliable-attr-for-shape?`, for attributes that are all of one kind, and the margin, that depends on what is around.
fn fits(action: Action, shape: &Shape, parent: Option<&Shape>) -> bool {
    let kind = shape.kind().map_or("", Keyword::name);
    match action {
        Action::Radius => matches!(kind, "frame" | "rect" | "image"),
        Action::Padding | Action::Gap => kind == "frame" && shape.get(Keyword::new("layout")).truthy(),
        Action::Margin => parent.is_some_and(has_any_layout),
        Action::Typography | Action::Text(_) => kind == "text",
        _ => matches!(kind, "bool" | "circle" | "rect" | "frame" | "image" | "path" | "svg-raw" | "text"),
    }
}

impl Given {
    /// `attributes` are all of one kind, as the program of Penpot gives them.
    pub fn new(
        files: &Files,
        file: Uuid,
        active: &Active,
        token: &str,
        attributes: &[Keyword],
        layer: &Shape,
        parent: Option<&Shape>,
    ) -> Result<Self> {
        let tokens = active_tokens(files, file)?.unwrap_or_default();
        let found = tokens.iter().find(|known| known.name == token);
        let (Some(found), Some(value)) = (found, active.token(token)?) else {
            return Err(Refused::new(format!("no token \"{token}\" in the sets that are on")));
        };
        let first = attributes.first().ok_or_else(|| Refused::new("a token needs the values that it gives"))?;
        let action = Action::of(*first)?;
        let kind = found.kind.name();
        if !attributes.iter().all(|attribute| takes(kind, *attribute)) || !fits(action, layer, parent) {
            return Err(Refused::new(format!("the token \"{token}\" does not go to that place of the layer")));
        }
        let mut set = Attributes::default();
        attributes.iter().for_each(|attribute| set.add(*attribute));
        let replaced = match kind {
            "typography" => LETTERS.iter().map(|name| Keyword::new(name)).collect(),
            kind if LETTERS.contains(&kind) => vec![Keyword::new("typography")],
            _ => Vec::new(),
        };
        Ok(Self {
            layer: layer.id(),
            token: token.into(),
            replaced,
            group: Group {
                action,
                attributes: set,
                values: vec![(value, vec![layer.id()])],
            },
        })
    }

    /// Writes the name of the token in the layer.
    pub fn name(&self, objects: &mut Objects) -> Result<()> {
        let key = Keyword::new("applied-tokens");
        let none = Objects::default();
        let mut page = Page::new(&none, objects);
        page.edit(&[self.layer], |shape| {
            let mut names: Map = map_of(&shape.get(key));
            for replaced in &self.replaced {
                names.remove(&(*replaced).into());
            }
            for attribute in self.group.attributes.walk() {
                names.set(attribute, self.token.as_str());
            }
            Ok(put(shape, key, from_map(names)))
        })
    }

    /// Writes its value. `current` are the layers of the page that is open.
    pub fn write(&self, active: &Active, current: &Objects, objects: &mut Objects) -> Result<Written> {
        let mut page = Page::new(current, objects);
        for (value, ids) in &self.group.values {
            run(&mut page, active, &self.group, *value, ids)?;
        }
        Ok(page.finish())
    }

    /// The parts of a text style, that the page writes one after another. Nothing else has any.
    pub fn parts(&self) -> &'static [&'static str] {
        if self.group.action == Action::Typography { &PARTS } else { &[] }
    }

    /// Writes only that part of its text style.
    pub fn write_part(&self, part: &str, active: &Active, current: &Objects, objects: &mut Objects) -> Result<Written> {
        let mut page = Page::new(current, objects);
        for (value, ids) in &self.group.values {
            text::part(&mut page, active, part, active.value(*value), ids)?;
        }
        Ok(page.finish())
    }
}

#[cfg(test)]
mod tests {
    use penpot_sync_engine::cljs::kw;

    use super::*;

    #[test]
    fn a_token_goes_only_to_what_its_type_gives() {
        assert!(takes("spacing", Keyword::new("p2")));
        assert!(takes("sizing", Keyword::new("height")));
        assert!(takes("typography", Keyword::new("typography")));
        assert!(!takes("spacing", kw::WIDTH));
        assert!(!takes("color", Keyword::new("r1")));
    }
}
