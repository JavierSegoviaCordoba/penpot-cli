// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What a board says of its layout and a layer of its place in it: the getters of `app.common.types.shape.layout`.

use super::points::greatest;
use crate::cljs::{Keyword, kw};
use crate::refused::{Refused, Result};
use crate::value::{Shape, Value};

/// A number of a layer, if it is there.
fn number(value: &Value) -> Result<Option<f64>> {
    match value.as_number() {
        None if !value.is_nil() => Err(Refused::new("a layout has a size that is not a number")),
        number => Ok(number),
    }
}

/// Four sides. One that is not there is 0, as JavaScript counts with it.
fn four(sides: &Value, keys: [Keyword; 4]) -> Result<[f64; 4]> {
    let mut all = [0.0; 4];
    for (side, key) in all.iter_mut().zip(keys) {
        *side = number(&sides.get(key))?.unwrap_or(0.0);
    }
    Ok(all)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Row,
    Column,
    /// A board can have a layout without saying it, and then neither `row?` nor `col?` are true.
    Unsaid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Start,
    Center,
    End,
    Stretch,
    Between,
    Around,
    Evenly,
    Unsaid,
}

impl Place {
    fn of(shape: &Shape, key: Keyword) -> Self {
        match shape.get(key).as_keyword().map(Keyword::name) {
            Some("start") => Self::Start,
            Some("center") => Self::Center,
            Some("end") => Self::End,
            Some("stretch") => Self::Stretch,
            Some("space-between") => Self::Between,
            Some("space-around") => Self::Around,
            Some("space-evenly") => Self::Evenly,
            _ => Self::Unsaid,
        }
    }

    /// The spaces of a line with this many layers, when the gaps are between them or also around.
    pub fn is_shared(self) -> bool {
        matches!(self, Self::Between | Self::Around | Self::Evenly)
    }
}

/// How a layer gets its width or its height.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sizing {
    Fixed,
    Fill,
    Auto,
}

fn sizing(shape: &Shape, key: Keyword) -> Sizing {
    match shape.get(key).as_keyword() {
        Some(kw::FILL) => Sizing::Fill,
        Some(kw::AUTO) => Sizing::Auto,
        _ => Sizing::Fixed,
    }
}

pub fn width_sizing(shape: &Shape) -> Sizing {
    sizing(shape, kw::LAYOUT_ITEM_H_SIZING)
}

pub fn height_sizing(shape: &Shape) -> Sizing {
    sizing(shape, kw::LAYOUT_ITEM_V_SIZING)
}

/// `auto?` and `fill?`.
pub fn has_sizing(shape: &Shape, wanted: Sizing) -> bool {
    width_sizing(shape) == wanted || height_sizing(shape) == wanted
}

fn direction(shape: &Shape) -> (Direction, bool) {
    match shape.get(kw::LAYOUT_FLEX_DIR).as_keyword().map(Keyword::name) {
        Some("row") => (Direction::Row, false),
        Some("row-reverse") => (Direction::Row, true),
        Some("column") => (Direction::Column, false),
        Some("column-reverse") => (Direction::Column, true),
        _ => (Direction::Unsaid, false),
    }
}

/// `reverse?`.
pub fn is_reverse(shape: &Shape) -> bool {
    direction(shape).1
}

/// `layout-justify-content`.
pub fn justify(shape: &Shape) -> Place {
    Place::of(shape, kw::LAYOUT_JUSTIFY_CONTENT)
}

/// A board with a flex layout.
#[derive(Clone, Copy, Debug)]
pub struct Board {
    pub direction: Direction,
    pub reverse: bool,
    pub wrap: bool,
    pub auto_width: bool,
    pub auto_height: bool,
    /// Along a line.
    pub justify: Place,
    /// Across a line.
    pub align: Place,
    /// The lines among them.
    pub content: Place,
    pub gap_row: f64,
    pub gap_column: f64,
    /// `paddings`.
    pub paddings: [f64; 4],
    /// The same as they were written, whatever `layout-padding-type` says.
    pub written_paddings: [f64; 4],
}

impl Board {
    pub fn of(shape: &Shape) -> Result<Self> {
        let (direction, reverse) = direction(shape);
        let gap = shape.get(kw::LAYOUT_GAP);
        let gap = |key| Ok(number(&gap.get(key))?.filter(|gap| gap.is_finite()).unwrap_or(0.0));
        let written = four(&shape.get(kw::LAYOUT_PADDING), [kw::P1, kw::P2, kw::P3, kw::P4])?;
        let simple = shape.get(kw::LAYOUT_PADDING_TYPE).as_keyword() == Some(Keyword::new("simple"));
        let content = shape.get(kw::LAYOUT_ALIGN_CONTENT);
        Ok(Self {
            direction,
            reverse,
            wrap: shape.get(kw::LAYOUT_WRAP_TYPE).as_keyword() == Some(Keyword::new("wrap")),
            auto_width: width_sizing(shape) == Sizing::Auto,
            auto_height: height_sizing(shape) == Sizing::Auto,
            justify: justify(shape),
            align: Place::of(shape, kw::LAYOUT_ALIGN_ITEMS),
            content: if content.is_nil() { Place::Stretch } else { Place::of(shape, kw::LAYOUT_ALIGN_CONTENT) },
            gap_row: gap(kw::ROW_GAP)?,
            gap_column: gap(kw::COLUMN_GAP)?,
            paddings: if simple { [written[0], written[1], written[0], written[1]] } else { written },
            written_paddings: written,
        })
    }

    pub fn is_row(&self) -> bool {
        self.direction == Direction::Row
    }

    pub fn is_column(&self) -> bool {
        self.direction == Direction::Column
    }

    /// `h-start?`, `h-center?` and `h-end?`, all in one.
    pub fn horizontal(&self) -> Place {
        match self.direction {
            Direction::Row => self.justify,
            Direction::Column => self.align,
            Direction::Unsaid => Place::Unsaid,
        }
    }

    /// `v-start?`, `v-center?` and `v-end?`.
    pub fn vertical(&self) -> Place {
        match self.direction {
            Direction::Row => self.align,
            Direction::Column => self.justify,
            Direction::Unsaid => Place::Unsaid,
        }
    }
}

/// A layer inside of a board with a layout.
#[derive(Clone, Copy, Debug)]
pub struct Item {
    pub fills_width: bool,
    pub fills_height: bool,
    /// `child-min-width`, `child-max-width` and the same of the height.
    pub min_width: f64,
    pub max_width: f64,
    pub min_height: f64,
    pub max_height: f64,
    /// `child-margins`.
    pub margins: [f64; 4],
    pub align_self: Place,
}

impl Item {
    pub fn of(shape: &Shape) -> Result<Self> {
        let (fills_width, fills_height) = (width_sizing(shape) == Sizing::Fill, height_sizing(shape) == Sizing::Fill);
        let limit = |fills: bool, key: Keyword, without: f64| {
            let said = if fills { number(&shape.get(key))? } else { None };
            Ok(said.map_or(without, |said| greatest(0.01, said)))
        };
        let margins = four(&shape.get(kw::LAYOUT_ITEM_MARGIN), [kw::M1, kw::M2, kw::M3, kw::M4])?;
        let multiple = shape.get(kw::LAYOUT_ITEM_MARGIN_TYPE).as_keyword() == Some(Keyword::new("multiple"));
        Ok(Self {
            fills_width,
            fills_height,
            min_width: limit(fills_width, kw::LAYOUT_ITEM_MIN_W, 0.01)?,
            max_width: limit(fills_width, kw::LAYOUT_ITEM_MAX_W, f64::INFINITY)?,
            min_height: limit(fills_height, kw::LAYOUT_ITEM_MIN_H, 0.01)?,
            max_height: limit(fills_height, kw::LAYOUT_ITEM_MAX_H, f64::INFINITY)?,
            margins: if multiple { margins } else { [margins[0], margins[1], margins[0], margins[1]] },
            align_self: Place::of(shape, kw::LAYOUT_ITEM_ALIGN_SELF),
        })
    }

    /// `child-width-margin`.
    pub fn margin_width(&self) -> f64 {
        self.margins[1] + self.margins[3]
    }

    /// `child-height-margin`.
    pub fn margin_height(&self) -> f64 {
        self.margins[0] + self.margins[2]
    }
}
