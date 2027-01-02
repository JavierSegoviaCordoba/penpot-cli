// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A new text: the operation `text`, with what the plugins of Penpot do for it.

use std::sync::Arc;

use anyhow::{Context, Result, bail};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw, next_id};
use penpot_sync_engine::component::{has_layout, in_copy};
use penpot_sync_engine::model::tree::with_parents;
use penpot_sync_engine::model::{Action, Change, ContainerId, Operation};
use penpot_sync_engine::value::{Matrix, Point, Rect, Shape, Value};

use crate::commit::By;
use crate::lettering::{Style, common, content, default_variant, font_style, variant_style, with_style};
use crate::operation::{Set, Text};
use crate::session::Session;
use crate::watch::Watch;

/// `setup-shape` of a text of one point.
fn new_text(id: Uuid, words: &str) -> Shape {
    let mut shape = Shape::default();
    let corners = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
    shape.set(kw::ID, id);
    shape.set(kw::TYPE, kw::TEXT);
    shape.set(kw::NAME, "Text");
    shape.set(kw::PARENT_ID, Uuid::ZERO);
    shape.set(kw::FRAME_ID, Uuid::ZERO);
    shape.set(kw::GROW_TYPE, Keyword::new("auto-width"));
    for (key, value) in [(kw::X, 0.0), (kw::Y, 0.0), (kw::WIDTH, 1.0), (kw::HEIGHT, 1.0), (kw::ROTATION, 0.0)] {
        shape.set(key, value);
    }
    shape.set(kw::SELRECT, Rect::make(0.0, 0.0, 1.0, 1.0));
    shape.set(kw::POINTS, Value::vector(corners.map(|(x, y)| Point { x, y }.into()).to_vec()));
    shape.set(kw::TRANSFORM, Matrix::UNIT);
    shape.set(kw::TRANSFORM_INVERSE, Matrix::UNIT);
    shape.set(kw::CONTENT, content(words));
    shape
}

impl<W: Watch> Session<'_, W> {
    pub(crate) fn text(&mut self, text: &Text) -> Result<()> {
        if text.text.is_empty() {
            bail!("a new text needs its words");
        }
        let board = match &text.to {
            Some(to) if to != "page" => Some(self.layer(to)?),
            _ => {
                self.page(text.page.as_deref())?;
                None
            }
        };
        let id = self.create_text(&text.text)?;
        if let Some(name) = &text.as_name {
            self.names.insert(name.clone(), id);
        }
        if let Some(board) = board {
            self.put_in(id, board, text.index)?;
            self.settle()?;
        }
        self.write_letters(id, text)?;
        for (token, asked) in &text.tokens {
            let tokens = [(token.clone(), asked.clone())].into_iter().collect();
            self.set(&Set {
                id: id.to_string(),
                tokens,
                ..Set::default()
            })?;
        }
        Ok(())
    }

    pub(crate) fn here(&self) -> ContainerId {
        ContainerId::Page(self.open.pages[self.open.page].id)
    }

    /// `createText`
    fn create_text(&mut self, words: &str) -> Result<Uuid> {
        let id = next_id();
        let change = Change {
            container: self.here(),
            action: Action::Add {
                id,
                parent_id: Some(Uuid::ZERO),
                frame_id: Some(Uuid::ZERO),
                index: None,
                ignore_touched: false,
                shape: Arc::new(new_text(id, words)),
            },
        };
        let group = self.history.new_group();
        self.commit_changes(By::Edit, group, &[change])?;
        self.rewritten.push(id);
        self.measure_later(&[id], None, false);
        Ok(id)
    }

    /// `appendChild` and `insertChild`, with `relocate-shapes`, for a layer that is new. The program asks for
    /// `naturalChildOrdering`, and the layers of a flex are kept from the last one.
    fn put_in(&mut self, id: Uuid, board: Uuid, index: Option<usize>) -> Result<()> {
        let objects = self.open.now();
        let parent = objects.get(board).context("the board is not there")?;
        if parent.kind() != Some(kw::FRAME) || has_layout(parent, kw::GRID) {
            bail!("a new layer in something that is not a board, or in a grid, is not done yet");
        }
        if with_parents(objects, board).any(|layer| in_copy(layer) || layer.kind() == Some(kw::GROUP) || layer.kind() == Some(Keyword::new("bool"))) {
            bail!("a new layer in a copy or in a group is not done yet");
        }
        if parent.get(Keyword::new("is-variant-container")).truthy() || parent.get(Keyword::new("blocked")).truthy() {
            bail!("a new layer in the board of some variants, or in a blocked one, is not done yet");
        }
        let count = parent.children().len();
        if index.is_some_and(|index| index > count) {
            bail!("index is after the last layer of the board");
        }
        let index = if has_layout(parent, kw::FLEX) {
            index.map_or(0, |index| count - index)
        } else {
            index.unwrap_or(count)
        };
        let container = self.here();
        let constraint = |attribute, value| Operation::untouched(attribute, Keyword::new(value));
        let moved = Action::Move {
            parent_id: board,
            shapes: vec![id],
            index: Some(index),
            ignore_touched: false,
            allow_altering_copies: false,
        };
        let tied = Action::Modify {
            id,
            operations: vec![
                constraint(Keyword::new("constraints-v"), "top"),
                constraint(Keyword::new("constraints-h"), "left"),
            ],
        };
        let changes = [moved, tied].map(|action| Change { container, action });
        let group = self.history.new_group();
        self.commit_changes(By::Edit, group, &changes)?;
        self.lay_out_later(None, vec![board, id]);
        self.settle()
    }

    /// The name and the letters of a new text, in the order of the program.
    fn write_letters(&mut self, id: Uuid, text: &Text) -> Result<()> {
        if let Some(name) = &text.name {
            let name = name.trim();
            if name.is_empty() || name.contains('/') {
                bail!("a name that is empty or that has a path is not done yet");
            }
            self.write(id, kw::NAME, name.into())?;
        }
        if let Some(grow_type) = &text.grow_type {
            if !matches!(grow_type.as_str(), "auto-width" | "auto-height" | "fixed") {
                bail!("growType is auto-width, auto-height or fixed");
            }
            self.write(id, kw::GROW_TYPE, Keyword::new(grow_type).into())?;
            self.measure_later(&[id], None, false);
        }
        if let Some(family) = &text.font_family {
            let fonts = self.fonts;
            let font = fonts
                .0
                .iter()
                .find(|font| font.family == *family)
                .with_context(|| format!("no font {family}"))?;
            let variant = default_variant(font).with_context(|| format!("the font {family} has no weight"))?;
            self.write_style(id, &font_style(font, variant))?;
            self.settle()?;
        }
        if let Some(weight) = &text.font_weight {
            self.write_variant(id, &plain(weight), None)?;
        }
        if let Some(style) = &text.font_style {
            self.write_variant(id, &self.letters(id, "font-weight")?, Some(style))?;
        }
        if let Some(size) = &text.font_size {
            let size = plain(size);
            size.parse::<f64>().ok().filter(|size| *size > 0.0).context("fontSize is a number")?;
            self.write_style(id, &vec![(Keyword::new("font-size"), size.as_str().into())])?;
        }
        Ok(())
    }

    fn letters(&self, id: Uuid, attribute: &str) -> Result<String> {
        let layer = self.open.now().get(id).context("the text is not there")?;
        let value = common(&layer.get(kw::CONTENT), Keyword::new(attribute));
        value
            .and_then(|value| value.as_text().map(str::to_owned))
            .context("the text has letters of several kinds")
    }

    /// `fontWeight` and `fontStyle` of the plugins. The weight looks first for one with the style that the letters have.
    fn write_variant(&mut self, id: Uuid, weight: &str, style: Option<&str>) -> Result<()> {
        let font = self.letters(id, "font-id")?;
        let fonts = self.fonts;
        let font = fonts
            .0
            .iter()
            .find(|known| known.id == font)
            .context("the font of the text is not known")?;
        let now = self.letters(id, "font-style")?;
        let wanted = style.unwrap_or(&now);
        let both = font.variants.iter().find(|variant| variant.weight == weight && variant.style == wanted);
        let variant = both.or_else(|| match style {
            Some(style) => font.variants.iter().find(|variant| variant.style == style),
            None => font.variants.iter().find(|variant| variant.weight == weight),
        });
        let variant = variant.with_context(|| format!("the font {} has no {weight} {wanted}", font.family))?;
        self.write_style(id, &variant_style(variant))
    }

    /// `update-shapes` of one attribute of a layer.
    fn write(&mut self, id: Uuid, attribute: Keyword, value: Value) -> Result<()> {
        let group = self.history.new_group();
        let page = self.open.page;
        self.commit(By::Edit, group, |session| {
            let objects = &mut session.open.pages[page].objects;
            let layer = objects.get(id).context("the layer is not there")?;
            if layer.get(attribute) == value {
                return Ok(());
            }
            let mut layer = layer.as_ref().clone();
            layer.set(attribute, value);
            if layer.kind() == Some(kw::TEXT) {
                session.open.texts.insert(id);
            }
            objects.set(id, layer);
            session.open.stage.update(objects)
        })
    }

    /// `update-attrs` of a text.
    fn write_style(&mut self, id: Uuid, style: &Style) -> Result<()> {
        let layer = self.open.now().get(id).context("the text is not there")?;
        let fixed = layer.get(kw::GROW_TYPE).as_keyword().map(Keyword::name) == Some("fixed");
        let content = with_style(&layer.get(kw::CONTENT), style);
        self.write(id, kw::CONTENT, content)?;
        let lacks = self.open.stage.lacks_fonts(self.open.now());
        if fixed {
            return if lacks { self.open.bring_fonts() } else { Ok(()) };
        }
        let other_font = style.iter().any(|(key, _)| key.name() == "font-id");
        if other_font && lacks {
            self.fonts_later.push(id);
            return Ok(());
        }
        if lacks {
            bail!("a weight that no text has yet is not done yet: Penpot measures the text before its letters come");
        }
        let (by, group) = if other_font {
            (By::Font, self.history.stacked())
        } else {
            (By::Edit, self.history.new_group())
        };
        self.resize(by, group, &[id], false)
    }

    /// The page of an operation that does not say a layer.
    fn page(&mut self, page: Option<&str>) -> Result<()> {
        let Some(page) = page else {
            anyhow::ensure!(self.open.pages.len() == 1, "say \"to\", the layer where it goes, or \"page\"");
            return Ok(());
        };
        let id = Uuid::parse(page).context("a page goes by its id")?;
        let page = self.open.pages.iter().position(|known| known.id == id).context("no page with that id")?;
        self.go_to(page)
    }
}

/// As `String` of JavaScript does, for a text or a number.
pub(crate) fn plain(value: &serde_json::Value) -> String {
    value.as_str().map_or_else(|| value.to_string(), str::to_owned)
}
