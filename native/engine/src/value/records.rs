// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The records of the geometry: `app.common.geom.point`, `matrix` and `rect`. One that lacks a number is not one of these:
//! it is kept as a tag, and the geometry refuses it.

use super::{Map, Value};
use crate::cljs::{Keyword, kw};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Matrix {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub e: f64,
    pub f: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
}

/// To tell a zero from a negative zero, and a NaN from another number.
pub fn bits<const N: usize>(numbers: [f64; N]) -> [u64; N] {
    numbers.map(f64::to_bits)
}

/// The numbers of a map that has those keys and no other.
fn numbers<const N: usize>(map: &Map, keys: [Keyword; N]) -> Option<[f64; N]> {
    if map.len() != N {
        return None;
    }
    let mut found = [0.0; N];
    for (place, key) in found.iter_mut().zip(keys) {
        *place = map.get(key).as_number()?;
    }
    Some(found)
}

impl Point {
    pub const KEYS: [Keyword; 2] = [kw::X, kw::Y];

    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub fn from_map(map: &Map) -> Option<Self> {
        let [x, y] = numbers(map, Self::KEYS)?;
        Some(Self { x, y })
    }

    pub fn same_bits(&self, other: &Self) -> bool {
        bits(self.numbers()) == bits(other.numbers())
    }

    pub const fn numbers(&self) -> [f64; 2] {
        [self.x, self.y]
    }
}

impl Matrix {
    pub const KEYS: [Keyword; 6] = [kw::A, kw::B, kw::C, kw::D, kw::E, kw::F];

    pub fn from_map(map: &Map) -> Option<Self> {
        let [a, b, c, d, e, f] = numbers(map, Self::KEYS)?;
        Some(Self { a, b, c, d, e, f })
    }

    pub const fn numbers(&self) -> [f64; 6] {
        [self.a, self.b, self.c, self.d, self.e, self.f]
    }
}

impl Rect {
    pub const KEYS: [Keyword; 8] = [kw::X, kw::Y, kw::WIDTH, kw::HEIGHT, kw::X1, kw::Y1, kw::X2, kw::Y2];

    pub fn from_map(map: &Map) -> Option<Self> {
        let [x, y, width, height, x1, y1, x2, y2] = numbers(map, Self::KEYS)?;
        Some(Self {
            x,
            y,
            width,
            height,
            x1,
            y1,
            x2,
            y2,
        })
    }

    pub const fn numbers(&self) -> [f64; 8] {
        [self.x, self.y, self.width, self.height, self.x1, self.y1, self.x2, self.y2]
    }
}

impl From<Matrix> for Value {
    fn from(value: Matrix) -> Self {
        Self::Matrix(value.into())
    }
}

impl From<Rect> for Value {
    fn from(value: Rect) -> Self {
        Self::Rect(value.into())
    }
}
