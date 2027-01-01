// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Any value of a Penpot file, as it is in memory. Nothing is thrown away: what the engine does not know is kept as it came.

mod equality;
mod fills;
mod fills_read;
mod geometry;
mod map;
mod pool;
mod records;
mod shape;

use std::sync::Arc;

pub use fills::{Fill, Fills, Gradient, Image, Paint, Stop};
pub use map::{Map, ordered};
pub use pool::Pool;
pub use records::{Matrix, Point, Rect};
pub use shape::Shape;

use crate::cljs::{Keyword, Uuid};

#[derive(Clone, Debug, Default)]
pub enum Value {
    #[default]
    Nil,
    Bool(bool),
    Number(f64),
    Text(Arc<Box<str>>),
    Keyword(Keyword),
    Uuid(Uuid),
    /// Milliseconds.
    Date(i64),
    Vector(Arc<Vec<Value>>),
    List(Arc<Vec<Value>>),
    Set(Arc<Vec<Value>>),
    Map(Arc<Map>),
    Point(Arc<Point>),
    Matrix(Arc<Matrix>),
    Rect(Arc<Rect>),
    Shape(Arc<Shape>),
    Fills(Arc<Fills>),
    /// The bytes of `app.common.types.path.impl/PathData`.
    Path(Arc<Vec<u8>>),
    /// A tag of transit that the engine has no type for, with what it holds.
    Tagged(Arc<(Box<str>, Value)>),
}

/// What is read when there is nothing.
pub static NIL: Value = Value::Nil;

impl Value {
    pub fn text(text: &str) -> Self {
        Self::Text(Arc::new(text.into()))
    }

    pub fn vector(items: Vec<Self>) -> Self {
        Self::Vector(Arc::new(items))
    }

    pub fn set(items: Vec<Self>) -> Self {
        Self::Set(Arc::new(items))
    }

    pub fn map(entries: impl IntoIterator<Item = (Keyword, Self)>) -> Self {
        Self::Map(Arc::new(entries.into_iter().map(|(k, v)| (Self::Keyword(k), v)).collect()))
    }

    pub fn is_nil(&self) -> bool {
        matches!(self, Self::Nil)
    }

    /// What `if` takes as yes.
    pub fn truthy(&self) -> bool {
        !matches!(self, Self::Nil | Self::Bool(false))
    }

    pub fn as_number(&self) -> Option<f64> {
        if let Self::Number(n) = self { Some(*n) } else { None }
    }

    pub fn as_keyword(&self) -> Option<Keyword> {
        if let Self::Keyword(k) = self { Some(*k) } else { None }
    }

    pub fn as_uuid(&self) -> Option<Uuid> {
        if let Self::Uuid(id) = self { Some(*id) } else { None }
    }

    pub fn as_text(&self) -> Option<&str> {
        if let Self::Text(text) = self { Some(text) } else { None }
    }

    pub fn as_map(&self) -> Option<&Map> {
        if let Self::Map(map) = self { Some(map) } else { None }
    }

    pub fn as_rect(&self) -> Option<Rect> {
        if let Self::Rect(rect) = self { Some(**rect) } else { None }
    }

    pub fn as_matrix(&self) -> Option<Matrix> {
        if let Self::Matrix(matrix) = self { Some(**matrix) } else { None }
    }

    pub fn as_point(&self) -> Option<Point> {
        if let Self::Point(point) = self { Some(**point) } else { None }
    }

    /// The things of a vector, a list or a set. Nil has none.
    pub fn items(&self) -> Option<&[Self]> {
        match self {
            Self::Nil => Some(&[]),
            Self::Vector(items) | Self::List(items) | Self::Set(items) => Some(items),
            _ => None,
        }
    }

    /// `(get value :key)`: nil when there is no such key, or the value has no keys.
    pub fn get(&self, key: Keyword) -> Self {
        match self {
            Self::Map(map) => map.get(key).clone(),
            Self::Shape(shape) => shape.get(key),
            Self::Point(point) => field(Point::KEYS, point.numbers(), key),
            Self::Matrix(matrix) => field(Matrix::KEYS, matrix.numbers(), key),
            Self::Rect(rect) => field(Rect::KEYS, rect.numbers(), key),
            _ => Self::Nil,
        }
    }
}

fn field<const N: usize>(keys: [Keyword; N], numbers: [f64; N], key: Keyword) -> Value {
    keys.iter().position(|known| *known == key).map(|at| numbers[at]).into()
}

impl From<f64> for Value {
    fn from(value: f64) -> Self {
        Self::Number(value)
    }
}

impl From<bool> for Value {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<Keyword> for Value {
    fn from(value: Keyword) -> Self {
        Self::Keyword(value)
    }
}

impl From<Uuid> for Value {
    fn from(value: Uuid) -> Self {
        Self::Uuid(value)
    }
}

impl From<Point> for Value {
    fn from(value: Point) -> Self {
        Self::Point(Arc::new(value))
    }
}

impl From<&str> for Value {
    fn from(value: &str) -> Self {
        Self::text(value)
    }
}

impl<T: Into<Self>> From<Option<T>> for Value {
    fn from(value: Option<T>) -> Self {
        value.map_or(Self::Nil, Into::into)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_small() {
        assert_eq!(size_of::<Value>(), 16);
    }
}
