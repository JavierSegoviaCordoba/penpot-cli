// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The bytes that the renderer reads: little endian, and an id is its four words from the highest one.

use penpot_sync_engine::cljs::Uuid;
use penpot_sync_engine::value::Matrix;

#[derive(Debug, Default)]
pub struct Bytes(pub Vec<u8>);

impl Bytes {
    pub fn u8(&mut self, number: u8) -> &mut Self {
        self.0.push(number);
        self
    }

    pub fn u32(&mut self, number: u32) -> &mut Self {
        self.0.extend(number.to_le_bytes());
        self
    }

    pub fn i32(&mut self, number: i32) -> &mut Self {
        self.0.extend(number.to_le_bytes());
        self
    }

    /// The renderer counts with 32 bits, and a number of a file has 64.
    pub fn f32(&mut self, number: f64) -> &mut Self {
        self.0.extend((number as f32).to_le_bytes());
        self
    }

    pub fn floats(&mut self, numbers: impl IntoIterator<Item = f64>) -> &mut Self {
        for number in numbers {
            self.f32(number);
        }
        self
    }

    pub fn id(&mut self, id: Uuid) -> &mut Self {
        for word in words(id) {
            self.u32(word);
        }
        self
    }

    pub fn matrix(&mut self, matrix: &Matrix) -> &mut Self {
        self.floats(matrix.numbers())
    }

    pub fn zeros(&mut self, count: usize) -> &mut Self {
        self.0.resize(self.0.len() + count, 0);
        self
    }
}

pub fn words(id: Uuid) -> [u32; 4] {
    let id = id.as_u128();
    [96, 64, 32, 0].map(|shift| (id >> shift) as u32)
}

/// A function that takes an id takes its words as four numbers.
pub fn word_numbers(id: Uuid) -> [f64; 4] {
    words(id).map(f64::from)
}

pub fn read_id(bytes: &[u8]) -> Uuid {
    let word = |at: usize| u128::from(u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]));
    Uuid::from_u128(word(0) << 96 | word(4) << 64 | word(8) << 32 | word(12))
}

pub fn read_f32(bytes: &[u8], at: usize) -> f64 {
    f64::from(f32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]))
}
