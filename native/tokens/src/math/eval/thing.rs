// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The things that an expression works with, and how JavaScript turns one into another.

use std::rc::Rc;

use super::Stop;
use super::parser::Step;
use crate::js::number;

#[derive(Clone, Debug)]
pub enum Thing<'a> {
    Undefined,
    Number(f64),
    Bool(bool),
    Text(Rc<str>),
    List(Rc<Vec<Thing<'a>>>),
    /// A function of the library, by its name.
    Function(&'static str),
    /// A function that the expression makes, by its place among them.
    Own(usize),
    /// A function that every object of JavaScript has.
    Native,
    /// Steps that are done when they are needed, which for JavaScript are an object.
    Later(&'a [Step]),
}

const OBJECT: &str = "[object Object]";

impl Thing<'_> {
    pub fn text(text: &str) -> Self {
        Self::Text(text.into())
    }

    pub fn truthy(&self) -> bool {
        match self {
            Self::Undefined => false,
            Self::Number(n) => *n != 0.0 && !n.is_nan(),
            Self::Bool(b) => *b,
            Self::Text(text) => !text.is_empty(),
            Self::List(_) | Self::Function(_) | Self::Own(_) | Self::Native | Self::Later(_) => true,
        }
    }

    pub fn is_function(&self) -> bool {
        matches!(self, Self::Function(_) | Self::Own(_) | Self::Native)
    }

    /// `String(thing)`
    pub fn to_text(&self) -> Result<String, Stop> {
        Ok(match self {
            Self::Undefined => "undefined".into(),
            Self::Number(n) => number::to_text(*n),
            Self::Bool(b) => b.to_string(),
            Self::Text(text) => text.to_string(),
            Self::List(items) => joined(items, ",")?,
            Self::Later(_) => OBJECT.into(),
            Self::Function(_) | Self::Own(_) | Self::Native => return Err(Stop::Unported("the text of a function")),
        })
    }

    /// `Number(thing)`. The text of a function is never a number.
    pub fn number(&self) -> f64 {
        match self {
            Self::Number(n) => *n,
            Self::Bool(b) => f64::from(u8::from(*b)),
            Self::Undefined => f64::NAN,
            Self::Text(text) => number::number(text),
            _ => self.to_text().map_or(f64::NAN, |text| number::number(&text)),
        }
    }

    /// If JavaScript compares it as a text.
    pub fn compares_as_text(&self) -> bool {
        !matches!(self, Self::Undefined | Self::Number(_) | Self::Bool(_))
    }
}

/// `===`
impl PartialEq for Thing<'_> {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Undefined, Self::Undefined) | (Self::Native, Self::Native) => true,
            (Self::Number(a), Self::Number(b)) => a == b,
            (Self::Bool(a), Self::Bool(b)) => a == b,
            (Self::Text(a), Self::Text(b)) => a == b,
            (Self::List(a), Self::List(b)) => Rc::ptr_eq(a, b),
            (Self::Function(a), Self::Function(b)) => a == b,
            (Self::Own(a), Self::Own(b)) => a == b,
            _ => false,
        }
    }
}

/// `list.join(between)`
pub fn joined(items: &[Thing], between: &str) -> Result<String, Stop> {
    let text = |thing: &Thing| {
        if matches!(thing, Thing::Undefined) {
            Ok(String::new())
        } else {
            thing.to_text()
        }
    };
    Ok(items.iter().map(text).collect::<Result<Vec<_>, _>>()?.join(between))
}
