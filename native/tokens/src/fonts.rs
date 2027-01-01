// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The fonts that Penpot knows, and which one a token means: `find-font-family` of frontend/src/app/main/fonts.cljs and `closest-variant` of
//! common/src/app/common/fonts.cljs (Penpot 2.20.0).

use penpot_sync_engine::value::Value;

#[derive(Clone, Debug)]
pub struct Variant {
    pub id: String,
    pub weight: String,
    pub style: String,
}

#[derive(Clone, Debug)]
pub struct Font {
    pub id: String,
    pub family: String,
    pub variants: Vec<Variant>,
}

/// In the order of the `fontsdb` of Penpot, which decides when two have the same family.
#[derive(Clone, Debug, Default)]
pub struct Fonts(pub Vec<Font>);

fn integer(text: &str) -> Option<i64> {
    let digits = text.trim_start();
    let end = digits.find(|c: char| !c.is_ascii_digit()).unwrap_or(digits.len());
    digits[..end].parse().ok()
}

impl Fonts {
    pub fn of_family(&self, family: &str) -> Option<&Font> {
        let family = family.to_lowercase();
        self.0.iter().find(|font| font.family.to_lowercase() == family)
    }

    /// The id of the variant of a font that is nearest to a weight; between two, the heavier.
    pub fn closest(&self, font: &Value, weight: &Value, style: &Value) -> Option<&str> {
        let font = self.0.iter().find(|known| font.as_text() == Some(&known.id))?;
        let weight = integer(weight.as_text()?)?;
        let style = style.as_text();
        let mut closest: Option<(&Variant, i64, i64)> = None;
        for variant in &font.variants {
            let own = integer(&variant.weight)?;
            let distance = (weight - own).abs();
            let same_style = style == Some(&variant.style);
            if distance == 0 && (style.is_none() || same_style) {
                return Some(&variant.id);
            }
            let better = closest.is_none_or(|(_, best_weight, best)| {
                distance < best || (distance == best && own > best_weight) || (own == best_weight && same_style)
            });
            if better {
                closest = Some((variant, own, distance));
            }
        }
        closest.map(|(variant, ..)| &*variant.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_variant() {
        let variant = |id: &str, weight: &str, style: &str| Variant {
            id: id.into(),
            weight: weight.into(),
            style: style.into(),
        };
        let variants = vec![
            variant("regular", "400", "normal"),
            variant("italic", "400", "italic"),
            variant("600", "600", "normal"),
        ];
        let fonts = Fonts(vec![Font {
            id: "one".into(),
            family: "One".into(),
            variants,
        }]);
        let closest = |weight: &str, style: Value| fonts.closest(&"one".into(), &weight.into(), &style);
        assert_eq!(closest("400", Value::Nil), Some("regular"));
        assert_eq!(closest("400", "italic".into()), Some("italic"));
        assert_eq!(closest("500", Value::Nil), Some("600"));
        assert_eq!(closest("100", "italic".into()), Some("italic"));
        assert_eq!(fonts.of_family("ONE").map(|font| &*font.id), Some("one"));
    }
}
