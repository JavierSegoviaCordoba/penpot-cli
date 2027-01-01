// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The variants of a font, and the nearest one to what a text asks for.

/// Where the file of a font is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// A file of Penpot itself, in `/fonts`.
    Builtin(String),
    /// The address of a font of Google.
    Google(String),
    /// The id of the file that a team uploaded.
    Custom(String),
}

#[derive(Clone, Debug)]
pub struct Variant {
    pub weight: u32,
    pub italic: bool,
    pub source: Source,
}

#[derive(Clone, Debug)]
pub struct Family {
    /// The one that the renderer knows it by. Zero is the font of Penpot, that is also taken for any unknown one.
    pub number: u128,
    pub variants: Vec<Variant>,
}

impl Family {
    /// `closest-variant` of `app.common.fonts`. With the same distance, the heaviest one.
    pub fn closest(&self, weight: u32, italic: bool) -> Option<&Variant> {
        let mut best: Option<&Variant> = None;
        for variant in &self.variants {
            let (far, same_style) = (variant.weight.abs_diff(weight), variant.italic == italic);
            if far == 0 && same_style {
                return Some(variant);
            }
            let better = best.is_none_or(|best| {
                let best_far = best.weight.abs_diff(weight);
                far < best_far || (far == best_far && variant.weight > best.weight) || (variant.weight == best.weight && same_style)
            });
            if better {
                best = Some(variant);
            }
        }
        best
    }
}

/// Source Sans Pro, `local-fonts`.
pub fn builtin() -> Family {
    const WEIGHTS: [(u32, &str, &str); 6] = [
        (200, "extralight", "extralightitalic"),
        (300, "light", "lightitalic"),
        (400, "regular", "italic"),
        (600, "semibold", "semibolditalic"),
        (700, "bold", "bolditalic"),
        (900, "black", "blackitalic"),
    ];
    let variant = |weight, file, italic| Variant {
        weight,
        italic,
        source: Source::Builtin(format!("sourcesanspro-{file}.ttf")),
    };
    let variants = WEIGHTS
        .iter()
        .flat_map(|(weight, file, italic)| [variant(*weight, file, false), variant(*weight, italic, true)]);
    Family {
        number: 0,
        variants: variants.collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_variant() {
        let family = builtin();
        let file = |weight, italic| family.closest(weight, italic).map(|variant| variant.source.clone());
        let builtin = |name: &str| Some(Source::Builtin(format!("sourcesanspro-{name}.ttf")));
        assert_eq!(file(400, false), builtin("regular"));
        assert_eq!(file(400, true), builtin("italic"));
        assert_eq!(file(500, false), builtin("semibold"));
        assert_eq!(file(800, true), builtin("blackitalic"));
        assert_eq!(file(100, false), builtin("extralight"));
    }
}
