// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The fonts that Penpot knows, and their files from a folder where they are kept with the names of the program: the end of their address with `_` between its parts.

use std::fs::{read, read_dir};
use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, Result};
use penpot_renderer::booleans::draw_with;
use penpot_renderer::fonts::{Catalog, Source};
use penpot_tokens::fonts::{Font, Fonts, Variant};
use serde::Deserialize;

use crate::stopped::{Kind, Stopped};

const GOOGLE: &str = "https://fonts.gstatic.com/s/";

pub fn read_font(folder: &Path, source: &Source) -> Result<Vec<u8>> {
    let (Source::Builtin(address) | Source::Google(address) | Source::Custom(address)) = source;
    let end = address.trim_start_matches(GOOGLE).replace('/', "_");
    let files = read_dir(folder).with_context(|| format!("the folder of the fonts, {}", folder.display()))?;
    let found = files
        .flatten()
        .map(|file| file.path())
        .find(|path| path.file_name().is_some_and(|name| name.to_string_lossy().ends_with(&end)));
    let path = found.ok_or_else(|| Stopped::error(Kind::Missing, format!("there is no file for the font {address}")))?;
    Ok(read(path)?)
}

/// The engine draws booleans with this renderer and with the fonts of a folder.
pub fn draw_booleans(renderer: &Path, catalog: &Arc<Catalog>, folder: &Path) {
    let folder = folder.to_owned();
    draw_with(renderer, catalog.clone(), move |source| read_font(&folder, source));
}

#[derive(Deserialize)]
struct Google {
    items: Vec<GoogleFont>,
}

#[derive(Deserialize)]
struct GoogleFont {
    family: String,
    variants: Vec<String>,
}

/// The variants of the one that Penpot brings: `local-fonts` of common/src/app/common/fonts.cljs.
const BUILTIN: [(&str, &str); 6] = [
    ("200", "200"),
    ("300", "300"),
    ("regular", "400"),
    ("600", "600"),
    ("bold", "700"),
    ("black", "900"),
];

fn builtin() -> Font {
    let variants = BUILTIN.iter().flat_map(|(id, weight)| {
        let italic = if *id == "regular" { "italic".to_owned() } else { format!("{id}italic") };
        [((*id).to_owned(), "normal"), (italic, "italic")].map(|(id, style)| Variant {
            id,
            weight: (*weight).to_owned(),
            style: style.to_owned(),
        })
    });
    Font {
        id: "sourcesanspro".to_owned(),
        family: "sourcesanspro".to_owned(),
        variants: variants.collect(),
    }
}

/// The one that Penpot brings, and the list of Google as `parse-gfont` of `app.main.fonts` leaves it.
pub fn known_fonts(google: &str) -> Result<Fonts> {
    let google: Google = serde_json::from_str(google).context("reading the list of fonts of Google")?;
    let fonts = google.items.into_iter().map(|font| Font {
        id: format!("gfont-{}", font.family.to_lowercase().replace(' ', "-")),
        variants: font.variants.iter().map(|id| variant(id)).collect(),
        family: font.family,
    });
    Ok(Fonts(std::iter::once(builtin()).chain(fonts).collect()))
}

/// `regular`, `italic`, `600` or `600italic`.
fn variant(id: &str) -> Variant {
    let weight = id.trim_end_matches("italic");
    let weight = if matches!(weight, "" | "regular") { "400" } else { weight };
    let style = if id.ends_with("italic") { "italic" } else { "normal" };
    Variant {
        id: id.to_owned(),
        weight: weight.to_owned(),
        style: style.to_owned(),
    }
}
