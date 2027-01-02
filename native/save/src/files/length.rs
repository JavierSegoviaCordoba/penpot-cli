// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! How long a text is for JavaScript, counted while it goes by.

use std::io::{self, Read};

pub struct Counted<R> {
    of: R,
    pub length: u64,
}

impl<R> Counted<R> {
    pub fn new(of: R) -> Self {
        Self { of, length: 0 }
    }
}

/// A letter is one, and two when it takes four bytes.
fn length(bytes: &[u8]) -> u64 {
    let starts = bytes.iter().filter(|byte| **byte & 0xC0 != 0x80).count();
    let long = bytes.iter().filter(|byte| **byte >= 0xF0).count();
    (starts + long) as u64
}

impl<R: Read> Read for Counted<R> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        let count = self.of.read(into)?;
        self.length += length(&into[..count]);
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_the_length_of_javascript() {
        for text in ["", "abc", "añ€", "🎨 a"] {
            assert_eq!(length(text.as_bytes()), text.encode_utf16().count() as u64, "{text}");
        }
    }
}
