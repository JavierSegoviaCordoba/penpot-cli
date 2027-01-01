// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The values that the tokens of the design have with the theme that is on.

use penpot_sync_engine::cljs::Keyword;
use penpot_sync_engine::value::Value;

/// A colour as it is painted.
#[derive(Clone, Debug, PartialEq)]
pub struct Paint {
    /// `#rrggbb`.
    pub color: String,
    pub opacity: f64,
}

/// Reads any way of writing a colour, as the crate of the tokens does. `None`: it is not one.
type ReadColour = Box<dyn Fn(&str) -> Option<Paint>>;

pub struct Tokens {
    /// {name {:resolved-value value}}
    all: Value,
    colour: ReadColour,
}

impl Tokens {
    pub fn new(all: Value, colour: impl Fn(&str) -> Option<Paint> + 'static) -> Self {
        Self {
            all,
            colour: Box::new(colour),
        }
    }

    /// The value of a token, by its name. Nil when nobody knows it.
    pub fn value(&self, name: &Value) -> Value {
        let found = self.all.as_map().and_then(|all| all.find(name));
        found.map_or(Value::Nil, |token| token.get(Keyword::new("resolved-value")))
    }

    pub fn paint(&self, value: &Value) -> Option<Paint> {
        (self.colour)(value.as_text()?)
    }
}
