// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `solve-roots*` of `app.common.types.path.helpers`.

use crate::geom::number::almost_zero;
use crate::geom::{cube_root, sine_cosine};

/// Where a + b t + c t² ... is zero. Penpot gives the numbers in this order: the one of t², the one of t, the one alone and the one of t³.
pub fn roots(a: f64, b: f64, c: f64, d: f64) -> impl Iterator<Item = f64> {
    let found = if !almost_zero(d) {
        cubic(a / d, b / d, c / d)
    } else if !almost_zero(a) {
        let root = f64::sqrt(b * b - 4.0 * a * c);
        [Some((-b + root) / (2.0 * a)), Some((-b - root) / (2.0 * a)), None]
    } else if !almost_zero(b) {
        [Some(-c / b), None, None]
    } else {
        [None; 3]
    };
    found.into_iter().flatten()
}

fn cubic(a: f64, b: f64, c: f64) -> [Option<f64>; 3] {
    let p = (3.0 * b - a * a) / 3.0;
    let q = (2.0 * a * a * a + -9.0 * a * b + 27.0 * c) / 27.0;
    let p3 = p / 3.0;
    let q2 = q / 2.0;
    let discriminant = q2 * q2 + p3 * p3 * p3;
    if discriminant < 0.0 {
        let mp3 = -p / 3.0;
        let r = f64::sqrt(mp3 * mp3 * mp3);
        let cosine = -q / (2.0 * r);
        let angle = libm::acos(cosine.clamp(-1.0, 1.0));
        let t1 = 2.0 * cubic_root(r);
        let root = |turn: f64| Some(t1 * sine_cosine((angle + turn) / 3.0).1 - a / 3.0);
        [root(0.0), root(2.0 * std::f64::consts::PI), root(4.0 * std::f64::consts::PI)]
    } else if almost_zero(discriminant) {
        let u1 = if q2 < 0.0 { cubic_root(-q2) } else { -cubic_root(q2) };
        [Some(2.0 * u1 - a / 3.0), Some(-u1 - a / 3.0), None]
    } else {
        let root = f64::sqrt(discriminant);
        [Some(cubic_root(root - q2) - cubic_root(root + q2) - a / 3.0), None, None]
    }
}

/// `cubicroot`.
fn cubic_root(value: f64) -> f64 {
    if value > 0.0 { cube_root(value) } else { -cube_root(-value) }
}
