// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The number that the renderer gives to each name, from `render-wasm/src/wasm` (`exporter/src/app/wasm/shared.js`), and what
//! `app.common.render-wasm.serializers` takes when there is none.

use penpot_sync_engine::value::Value;

pub struct Codes {
    names: &'static [&'static str],
    other: u8,
}

impl Codes {
    const fn new(names: &'static [&'static str], other: u8) -> Self {
        Self { names, other }
    }

    pub fn of(&self, value: &Value) -> u8 {
        let name = match value {
            Value::Keyword(keyword) => keyword.name(),
            Value::Text(text) => text,
            _ => return self.other,
        };
        self.names.iter().position(|known| *known == name).map_or(self.other, |at| at as u8)
    }
}

const ALONG: [&str; 7] = ["start", "end", "center", "space-between", "space-around", "space-evenly", "stretch"];
const ACROSS: [&str; 4] = ["start", "end", "center", "stretch"];
const SELF: [&str; 6] = ["none", "auto", "start", "end", "center", "stretch"];

pub const SHAPE: Codes = Codes::new(&["frame", "group", "bool", "rect", "path", "text", "circle", "svg-raw"], 3);
pub const CONSTRAINT_H: Codes = Codes::new(&["none", "left", "right", "leftright", "center", "scale"], 0);
pub const CONSTRAINT_V: Codes = Codes::new(&["none", "top", "bottom", "topbottom", "center", "scale"], 0);
pub const BOOL: Codes = Codes::new(&["union", "difference", "intersection", "exclude"], 0);
pub const GROW: Codes = Codes::new(&["fixed", "auto-width", "auto-height"], 0);

pub const FLEX_DIRECTION: Codes = Codes::new(&["row", "row-reverse", "column", "column-reverse"], 0);
pub const GRID_DIRECTION: Codes = Codes::new(&["row", "column"], 0);
pub const ALIGN_ITEMS: Codes = Codes::new(&ACROSS, 0);
pub const ALIGN_CONTENT: Codes = Codes::new(&ALONG, 6);
pub const JUSTIFY_ITEMS: Codes = Codes::new(&ACROSS, 0);
pub const JUSTIFY_CONTENT: Codes = Codes::new(&ALONG, 6);
pub const WRAP: Codes = Codes::new(&["wrap", "nowrap"], 1);
pub const TRACK: Codes = Codes::new(&["percent", "flex", "auto", "fixed"], 0);
pub const SIZING: Codes = Codes::new(&["fill", "fix", "auto"], 1);
pub const ALIGN_SELF: Codes = Codes::new(&SELF, 0);
pub const JUSTIFY_SELF: Codes = Codes::new(&SELF, 0);

pub const VERTICAL_ALIGN: Codes = Codes::new(&["top", "center", "bottom"], 0);
pub const TEXT_ALIGN: Codes = Codes::new(&["left", "center", "right", "justify"], 0);
pub const TEXT_DIRECTION: Codes = Codes::new(&["ltr", "rtl"], 0);
pub const TEXT_DECORATION: Codes = Codes::new(&["none", "underline", "line-through", "overline"], 0);
pub const TEXT_TRANSFORM: Codes = Codes::new(&["none", "uppercase", "lowercase", "capitalize"], 0);
