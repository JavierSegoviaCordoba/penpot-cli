// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Compares what this crate says with what Penpot said of the same cases (see recorder/).

pub mod expressions;
pub mod layers;
pub mod values;

/// What came out of a comparison.
#[derive(Debug, Default)]
pub struct Report {
    pub equal: usize,
    /// Nothing is written with an error, whichever it is. These are equal too.
    pub other_errors: usize,
    pub refused: Vec<String>,
    pub different: Vec<String>,
}
