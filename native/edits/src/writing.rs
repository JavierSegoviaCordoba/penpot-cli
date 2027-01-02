// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! How the letters of a text are, with what the plugins of Penpot do for it.

use anyhow::{Context, Result, bail, ensure};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::model::ContainerId;

use crate::asked::Set;
use crate::commit::By;
use crate::lettering::{Style, common, default_variant, font_style, variant_style, with_style, with_words, words};
use crate::painting::fills;
use crate::session::Session;
use crate::watch::Watch;

impl<W: Watch> Session<'_, W> {
    pub(crate) fn here(&self) -> ContainerId {
        ContainerId::Page(self.open.pages[self.open.page].id)
    }

    /// The letters of a text, in the order of the program.
    pub(crate) fn write_letters(&mut self, id: Uuid, text: &Set) -> Result<()> {
        if let Some(asked) = &text.text {
            ensure!(!asked.is_empty(), "the text must have letters");
            let layer = self.open.now().get(id).context("the text is not there")?;
            let content = layer.get(kw::CONTENT);
            if words(&content) != *asked {
                self.write(id, kw::CONTENT, with_words(&content, asked))?;
                self.measure_later(&[id], None, false);
            }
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
            self.write_number(id, "fontSize", "font-size", &size, (3.0, 1000.0))?;
        }
        self.write_spaces(id, text)?;
        if let Some(align) = &text.align {
            ensure!(
                ["center", "left", "right", "justify"].contains(&align.as_str()),
                "align is left, center, right or justify"
            );
            self.write_style(id, &vec![(Keyword::new("text-align"), align.as_str().into())])?;
        }
        if let Some(asked) = &text.fills {
            self.write_style(id, &vec![(kw::FILLS, fills(asked)?)])?;
        }
        Ok(())
    }

    /// What goes between the size and the side of the letters.
    fn write_spaces(&mut self, id: Uuid, text: &Set) -> Result<()> {
        let numbers = [
            ("lineHeight", "line-height", &text.line_height),
            ("letterSpacing", "letter-spacing", &text.letter_spacing),
        ];
        for (name, attribute, asked) in numbers {
            if let Some(asked) = asked {
                self.write_number(id, name, attribute, &plain(asked), (-200.0, 200.0))?;
            }
        }
        let cases = ["uppercase", "capitalize", "lowercase", "none", "unset"].as_slice();
        let words = [
            ("textTransform", "text-transform", &text.text_transform, cases),
            (
                "textDecoration",
                "text-decoration",
                &text.text_decoration,
                &["underline", "line-through", "none"],
            ),
            ("direction", "text-direction", &text.direction, &["ltr", "rtl"]),
        ];
        for (name, attribute, asked, all) in words {
            if let Some(asked) = asked {
                ensure!(all.contains(&asked.as_str()), "{name} is one of {}", all.join(", "));
                self.write_style(id, &vec![(Keyword::new(attribute), asked.as_str().into())])?;
            }
        }
        Ok(())
    }

    /// `valid-numeric-text-in-range?`
    fn write_number(&mut self, id: Uuid, name: &str, attribute: &str, asked: &str, (least, most): (f64, f64)) -> Result<()> {
        let asked = asked.trim();
        let digits = |letter: char| letter.is_ascii_digit() || letter == '.' || letter == '-';
        let number = asked
            .parse::<f64>()
            .ok()
            .filter(|number| asked.chars().all(digits) && (least..=most).contains(number));
        number.with_context(|| format!("{name} is a number from {least} to {most}"))?;
        self.write_style(id, &vec![(Keyword::new(attribute), asked.into())])
    }

    /// Where the words are in a text that is higher than them.
    pub(crate) fn align_down(&mut self, id: Uuid, align: &str) -> Result<()> {
        ensure!(["top", "center", "bottom"].contains(&align), "verticalAlign is top, center or bottom");
        self.write_style(id, &vec![(Keyword::new("vertical-align"), align.into())])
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
    pub(crate) fn page(&mut self, page: Option<&str>) -> Result<()> {
        let Some(page) = page else {
            anyhow::ensure!(self.open.pages.len() == 1, "say \"to\", the layer where it goes, or \"page\"");
            return Ok(());
        };
        let id = self.page_id(page)?;
        let page = self.open.pages.iter().position(|known| known.id == id).context("no page with that id")?;
        self.go_to(page)
    }

    /// A page by its id, by the name that an operation gave it, or by its own name when only one has it.
    pub(crate) fn page_id(&self, page: &str) -> Result<Uuid> {
        let pages = || self.open.pages.iter().map(|page| page.id);
        if let Some(id) = self.names.get(page).copied().or_else(|| Uuid::parse(page)) {
            anyhow::ensure!(pages().any(|known| known == id), "no page with that id");
            return Ok(id);
        }
        let mut called = pages().filter(|id| self.in_page(*id).get(kw::NAME).as_text() == Some(page));
        let id = called.next().with_context(|| format!("no page {page}"))?;
        anyhow::ensure!(called.next().is_none(), "several pages called {page}: say the id of one");
        Ok(id)
    }
}

/// As `String` of JavaScript does, for a text or a number.
pub(crate) fn plain(value: &serde_json::Value) -> String {
    value.as_str().map_or_else(|| value.to_string(), str::to_owned)
}
