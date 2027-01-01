// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `attributes->shape-update` of frontend/src/app/main/data/workspace/tokens/application.cljs: which function writes each attribute.

use std::sync::LazyLock;

use penpot_sync_engine::cljs::{Keyword, hash};
use penpot_sync_engine::refused::{Refused, Result};

use crate::order::of_keywords;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Radius,
    Colour,
    StrokeWidth,
    Dimensions,
    Opacity,
    Shadow,
    Typography,
    /// One attribute of a text.
    Text(Keyword),
    Padding,
    Margin,
    Gap,
    Limits,
}

const SIZES: [&str; 2] = ["width", "height"];
const LIMITS: [&str; 4] = ["layout-item-min-w", "layout-item-min-h", "layout-item-max-w", "layout-item-max-h"];

fn keywords(names: &[&str]) -> Vec<Keyword> {
    names.iter().map(|name| Keyword::new(name)).collect()
}

/// The limits of a size are in two entries of the map of Penpot, and the last one in the order of their hashes stays.
static LIMITS_ARE_DIMENSIONS: LazyLock<bool> = LazyLock::new(|| {
    let place = |names: &[&str]| hash::walk_order(of_keywords(&keywords(names)));
    place(&[&SIZES[..], &LIMITS[..]].concat()) > place(&LIMITS)
});

impl Action {
    pub fn of(attribute: Keyword) -> Result<Self> {
        Ok(match attribute.name() {
            "r1" | "r2" | "r3" | "r4" => Self::Radius,
            "fill" | "stroke-color" => Self::Colour,
            "stroke-width-top" | "stroke-width-right" | "stroke-width-bottom" | "stroke-width-left" => Self::StrokeWidth,
            "width" | "height" => Self::Dimensions,
            "opacity" => Self::Opacity,
            "shadow" => Self::Shadow,
            "typography" => Self::Typography,
            "font-family" | "font-size" | "font-weight" | "letter-spacing" | "line-height" | "text-case" | "text-decoration" => Self::Text(attribute),
            "p1" | "p2" | "p3" | "p4" => Self::Padding,
            "m1" | "m2" | "m3" | "m4" => Self::Margin,
            "row-gap" | "column-gap" => Self::Gap,
            name if LIMITS.contains(&name) => {
                if *LIMITS_ARE_DIMENSIONS {
                    Self::Dimensions
                } else {
                    Self::Limits
                }
            }
            "x" | "y" | "rotation" => return Err(Refused::new("a layer has its place or its turn from a token, and that is not done yet")),
            name => {
                return Err(Refused::new(format!(
                    "a layer has a token in {name}, where Penpot does not know how to write it"
                )));
            }
        })
    }

    /// The attributes of the kinds that a dimension writes.
    pub fn attributes(self) -> Vec<Keyword> {
        keywords(match self {
            Self::Radius => &["r1", "r2", "r3", "r4"],
            Self::StrokeWidth => &["stroke-width-top", "stroke-width-right", "stroke-width-bottom", "stroke-width-left"],
            Self::Dimensions => &SIZES,
            Self::Padding => &["p1", "p2", "p3", "p4"],
            Self::Margin => &["m1", "m2", "m3", "m4"],
            Self::Gap => &["row-gap", "column-gap"],
            Self::Limits => &LIMITS,
            _ => &[],
        })
    }
}
