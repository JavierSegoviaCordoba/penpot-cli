// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The parts of a colour, between 0 and 1.

use crate::js::number::parse_float;

/// A part as it came: the numbers keep their text, as `1.0` is all of it and `1` is not.
#[derive(Clone, Debug)]
pub enum Part {
    Number(f64),
    Text(String),
}

impl Part {
    fn number(&self) -> f64 {
        match self {
            Self::Number(n) => *n,
            Self::Text(text) => parse_float(text),
        }
    }

    fn is_percent(&self) -> bool {
        matches!(self, Self::Text(text) if text.contains('%'))
    }

    /// `convertToPercentage`: a part that is not more than 1 is a part of 1.
    pub fn of_hundred(self) -> Self {
        let whole = match &self {
            Self::Number(n) => *n,
            Self::Text(text) => crate::js::number::number(text),
        };
        if whole <= 1.0 {
            Self::Text(crate::js::number::to_text(whole * 100.0) + "%")
        } else {
            self
        }
    }

    /// `bound01`
    pub fn bound(&self, max: f64) -> f64 {
        let is_one = matches!(self, Self::Text(text) if text.contains('.')) && self.number() == 1.0;
        let percent = is_one || self.is_percent();
        let n = if is_one { 100.0 } else { self.number() };
        let mut n = max.min(n.max(0.0));
        if percent {
            n = (n * max).trunc() / 100.0;
        }
        if (n - max).abs() < 0.000_001 { 1.0 } else { n % max / max }
    }

    /// `boundAlpha`
    pub fn alpha(&self) -> f64 {
        let n = self.number();
        if n.is_nan() || !(0.0..=1.0).contains(&n) { 1.0 } else { n }
    }
}
