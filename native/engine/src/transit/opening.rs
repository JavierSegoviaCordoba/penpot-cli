// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The first thing of an array of transit, that says what the array is.

use std::fmt;

use serde::de::{DeserializeSeed, Deserializer, Error, SeqAccess, Visitor};

use super::read::Node;
use super::read_text::Text;

pub enum Opening {
    /// `"^ "`: keys and values come after it.
    Map,
    Other(Text),
}

pub struct First<'a>(pub Node<'a>);

impl<'de> DeserializeSeed<'de> for First<'_> {
    type Value = Opening;

    fn deserialize<D: Deserializer<'de>>(self, source: D) -> Result<Opening, D::Error> {
        source.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for First<'_> {
    type Value = Opening;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.expecting(f)
    }

    fn visit_unit<E: Error>(self) -> Result<Opening, E> {
        self.0.visit_unit().map(Opening::Other)
    }

    fn visit_bool<E: Error>(self, value: bool) -> Result<Opening, E> {
        self.0.visit_bool(value).map(Opening::Other)
    }

    fn visit_i64<E: Error>(self, value: i64) -> Result<Opening, E> {
        self.0.visit_i64(value).map(Opening::Other)
    }

    fn visit_u64<E: Error>(self, value: u64) -> Result<Opening, E> {
        self.0.visit_u64(value).map(Opening::Other)
    }

    fn visit_f64<E: Error>(self, value: f64) -> Result<Opening, E> {
        self.0.visit_f64(value).map(Opening::Other)
    }

    fn visit_str<E: Error>(self, text: &str) -> Result<Opening, E> {
        if text == "^ " {
            Ok(Opening::Map)
        } else {
            self.0.visit_str(text).map(Opening::Other)
        }
    }

    fn visit_seq<A: SeqAccess<'de>>(self, source: A) -> Result<Opening, A::Error> {
        self.0.visit_seq(source).map(Opening::Other)
    }
}
