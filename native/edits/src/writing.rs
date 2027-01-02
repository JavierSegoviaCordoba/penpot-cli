// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! How the letters of a text are, with what the plugins of Penpot do for it.

use anyhow::{Context, Result, bail, ensure};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::model::ContainerId;

use crate::asked::Set;
use crate::commit::By;
use crate::lettering::{Style, common, default_variant, font_style, variant_style, with_style};
use crate::painting::fills;
use crate::session::Session;
use crate::watch::Watch;

impl<W: Watch> Session<'_, W> {
    pub(crate) fn here(&self) -> ContainerId {
        ContainerId::Page(self.open.pages[self.open.page].id)
    }

    /// The letters of a text, in the order of the program.
    pub(crate) fn write_letters(&mut self, id: Uuid, text: &Set) -> Result<()> {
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
        let named = self.names.get(page).copied();
        let id = named.or_else(|| Uuid::parse(page)).context("a page goes by its id")?;
        let page = self.open.pages.iter().position(|known| known.id == id).context("no page with that id")?;
        self.go_to(page)
    }
}

/// As `String` of JavaScript does, for a text or a number.
pub(crate) fn plain(value: &serde_json::Value) -> String {
    value.as_str().map_or_else(|| value.to_string(), str::to_owned)
}
