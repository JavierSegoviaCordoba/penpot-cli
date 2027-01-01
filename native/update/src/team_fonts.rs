// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The fonts that the team put in Penpot, as `fonts-fetched` of frontend/src/app/main/data/fonts.cljs keeps them.

use anyhow::{Context, Result};
use penpot_renderer::fonts::CustomFont;
use penpot_sync_engine::cljs::Uuid;
use penpot_tokens::fonts::{Font, Variant};
use serde::Deserialize;

/// A variant of a font, with what `get-font-variants` of the server says of it.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TeamFont {
    pub font_id: String,
    pub font_family: String,
    pub font_weight: u32,
    pub font_style: String,
    pub ttf_file_id: String,
}

/// For the renderer.
pub fn custom(fonts: &[TeamFont]) -> Result<Vec<CustomFont>> {
    let one = |font: &TeamFont| {
        let not_an_id = || format!("{} is not the id of a font", font.font_id);
        Ok(CustomFont {
            font_id: Uuid::parse(&font.font_id).with_context(not_an_id)?,
            weight: font.font_weight,
            italic: font.font_style == "italic",
            ttf_file_id: font.ttf_file_id.clone(),
        })
    };
    fonts.iter().map(one).collect()
}

/// For the tokens.
pub fn known(fonts: &[TeamFont]) -> Vec<Font> {
    let mut known: Vec<Font> = Vec::new();
    for font in fonts {
        let id = format!("custom-{}", font.font_id);
        let place = known.iter().position(|known| known.id == id).unwrap_or_else(|| {
            known.push(Font {
                id,
                family: font.font_family.clone(),
                variants: Vec::new(),
            });
            known.len() - 1
        });
        known[place].variants.push(Variant {
            id: format!("{}-{}", font.font_style, font.font_weight),
            weight: font.font_weight.to_string(),
            style: font.font_style.clone(),
        });
    }
    for font in &mut known {
        // As `sort-by` of texts.
        font.variants
            .sort_by(|a, b| (&a.weight, a.style != "normal").cmp(&(&b.weight, b.style != "normal")));
    }
    known
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_variants_of_a_font_are_together_and_in_order() {
        let font = |weight: u32, style: &str| TeamFont {
            font_id: "00000000-0000-8000-8000-0000000000a2".into(),
            font_family: "Acme Sans".into(),
            font_weight: weight,
            font_style: style.into(),
            ttf_file_id: "a3".into(),
        };
        let fonts = [font(700, "normal"), font(400, "italic"), font(400, "normal")];
        let known = known(&fonts);
        assert_eq!(known.len(), 1);
        assert_eq!(known[0].id, "custom-00000000-0000-8000-8000-0000000000a2");
        let ids: Vec<&str> = known[0].variants.iter().map(|variant| &*variant.id).collect();
        assert_eq!(ids, ["normal-400", "italic-400", "normal-700"]);
        assert_eq!(custom(&fonts).unwrap().len(), 3);
    }
}
