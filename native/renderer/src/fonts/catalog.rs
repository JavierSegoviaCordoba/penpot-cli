// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The fonts that a file can use: the one of Penpot, the ones of Google that it knows, and the ones of the team.

use std::collections::{BTreeMap, HashMap};

use anyhow::{Context, Result};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::value::Value;
use serde::Deserialize;

use super::family::{Family, Source, Variant, builtin};
use super::{Face, scripts};
use crate::page::text;

const BUILTIN: &str = "sourcesanspro";

#[derive(Default)]
pub struct Catalog {
    families: HashMap<String, Family>,
}

/// A variant of a font of the team, as `get-font-variants` of the server says it.
#[derive(Clone, Debug)]
pub struct CustomFont {
    pub font_id: Uuid,
    pub weight: u32,
    pub italic: bool,
    pub ttf_file_id: String,
}

#[derive(Deserialize)]
struct Google {
    items: Vec<GoogleFont>,
}

#[derive(Deserialize)]
struct GoogleFont {
    family: String,
    variants: Vec<String>,
    files: BTreeMap<String, String>,
}

impl Catalog {
    /// `google` is the list of Penpot, `common/resources/fonts/gfonts.*.json`.
    pub fn read(google: &str, team: &[CustomFont]) -> Result<Self> {
        let google: Google = serde_json::from_str(google).context("reading the list of fonts of Google")?;
        let mut families = HashMap::from([(BUILTIN.to_owned(), builtin())]);
        for (place, font) in google.items.into_iter().enumerate() {
            let id = format!("gfont-{}", font.family.to_lowercase().replace(' ', "-"));
            families.insert(id, font.family(place as u128 + 1));
        }
        let mut team = team.to_vec();
        team.sort_by_key(|font| (font.weight, font.italic));
        for font in team {
            let family = families.entry(format!("custom-{}", font.font_id)).or_insert(Family {
                number: font.font_id.as_u128(),
                variants: Vec::new(),
            });
            family.variants.push(Variant {
                weight: font.weight,
                italic: font.italic,
                source: Source::Custom(font.ttf_file_id),
            });
        }
        Ok(Self { families })
    }

    pub fn number(&self, font: &str) -> Uuid {
        Uuid::from_u128(self.families.get(font).map_or(0, |family| family.number))
    }

    /// The file of a face; the one of Penpot when the font is not known.
    pub fn source(&self, face: &Face) -> Option<&Source> {
        let family = self.families.get(&*face.font).or_else(|| self.families.get(BUILTIN))?;
        family
            .closest(face.weight, face.italic)
            .or_else(|| family.variants.first())
            .map(|variant| &variant.source)
    }

    /// The face that a piece of text is written with: the variant of its font nearest to what it says (`normalize-span-font`).
    pub fn face(&self, span: &Value, paragraph: &Value) -> Face {
        let (weight, italic) = self.variant(
            paragraph,
            text::weight(&paragraph.get(kw::FONT_WEIGHT)),
            is_italic(paragraph).unwrap_or(false),
        );
        let own = span.get(kw::FONT_WEIGHT);
        let own = if own.is_nil() { weight } else { text::weight(&own) };
        let (weight, italic) = self.variant(span, own, is_italic(span).unwrap_or(italic));
        let font = span.get(kw::FONT_ID);
        Face::new(font.as_text().unwrap_or(BUILTIN), weight, italic)
    }

    fn variant(&self, node: &Value, weight: u32, italic: bool) -> (u32, bool) {
        let font = node.get(kw::FONT_ID);
        let family = font.as_text().and_then(|font| self.families.get(font));
        let nearest = family.and_then(|family| family.closest(weight, italic));
        nearest.map_or((weight, italic), |variant| (variant.weight, variant.italic))
    }

    /// The faces that the texts of a page need, with the ones for the letters that their fonts do not have, always in the same order.
    pub fn faces(&self, pages: &[&Objects], ids: impl Fn(&Objects) -> Vec<Uuid>) -> Vec<Face> {
        let mut faces = Vec::new();
        for page in pages {
            let texts = ids(page)
                .into_iter()
                .filter_map(|id| page.get(id))
                .filter(|layer| layer.kind() == Some(kw::TEXT));
            for paragraph in texts.flat_map(|layer| text::paragraphs(&layer.get(kw::CONTENT))) {
                for span in text::children(&paragraph) {
                    faces.push(self.face(&span, &paragraph));
                    let words = text::words(&span);
                    let words = words.as_text().unwrap_or_default();
                    faces.extend(scripts::fonts(words).map(|font| Face::fallback(font, false)));
                    faces.extend(scripts::has_emoji(words).then(|| Face::fallback(scripts::EMOJI_FONT, true)));
                }
            }
        }
        faces.sort_by(|a, b| a.order().cmp(&b.order()));
        faces.dedup();
        faces
    }
}

fn is_italic(node: &Value) -> Option<bool> {
    let style = node.get(kw::FONT_STYLE);
    let name = style.as_keyword().map(Keyword::name);
    style.as_text().or(name).map(|style| style == "italic")
}

impl GoogleFont {
    fn family(self, number: u128) -> Family {
        let Self { variants, files, .. } = self;
        let variants = variants.into_iter().filter_map(|id| {
            let digits = id.trim_end_matches(|c: char| !c.is_ascii_digit());
            Some(Variant {
                weight: if digits.is_empty() { 400 } else { digits.parse().ok()? },
                italic: id.ends_with("italic"),
                source: Source::Google(files.get(&id)?.clone()),
            })
        });
        Family {
            number,
            variants: variants.collect(),
        }
    }
}
