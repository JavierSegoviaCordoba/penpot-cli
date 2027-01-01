// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `transformDimension.js`: a number without a unit is in px.

use crate::js::Js;
use crate::js::number::{number, parse_float};

fn part_in_px(part: &str) -> String {
    if !number(part).is_nan() && !part.is_empty() && parse_float(part) != 0.0 {
        format!("{part}px")
    } else {
        part.into()
    }
}

pub fn in_px(value: &mut Js) {
    *value = Js::Text(value.to_text().split(' ').map(part_in_px).collect::<Vec<_>>().join(" "));
}
