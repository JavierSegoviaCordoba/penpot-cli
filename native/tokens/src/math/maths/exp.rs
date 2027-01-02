// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

use super::{high, two_to};

const LN2_HIGH: f64 = 6.93147180369123816490e-01;
const LN2_LOW: f64 = 1.90821492927058770002e-10;
const P1: f64 = 1.66666666666666019037e-01;
const P2: f64 = -2.77777777770155933842e-03;
const P3: f64 = 6.61375632143793436117e-05;
const P4: f64 = -1.65339022054652515390e-06;
const P5: f64 = 4.13813679705723846039e-08;

#[expect(clippy::cast_possible_truncation)]
pub fn exp(x: f64) -> f64 {
    if x.is_nan() || x == f64::INFINITY {
        return x;
    }
    if x > 7.09782712893383973096e+02 {
        return f64::INFINITY;
    }
    if x < -7.45133219101941108420e+02 {
        return 0.0;
    }
    let size = high(x) & 0x7fff_ffff;
    let (mut k, mut above, mut below) = (0, 0.0, 0.0);
    if size > 0x3fd6_2e42 {
        if size < 0x3ff0_a2b2 {
            if x == 1.0 {
                return std::f64::consts::E;
            }
            k = if x < 0.0 { -1 } else { 1 };
        } else {
            k = (std::f64::consts::LOG2_E * x + if x < 0.0 { -0.5 } else { 0.5 }) as i32;
        }
        above = x - f64::from(k) * LN2_HIGH;
        below = f64::from(k) * LN2_LOW;
    } else if size < 0x3e30_0000 {
        return 1.0 + x;
    }
    let x = if k == 0 { x } else { above - below };
    let t = x * x;
    let c = x - t * (P1 + t * (P2 + t * (P3 + t * (P4 + t * P5))));
    if k == 0 {
        return 1.0 - ((x * c) / (c - 2.0) - x);
    }
    let y = 1.0 - ((below - (x * c) / (2.0 - c)) - above);
    match k {
        1024 => y * 2.0 * two_to(1023),
        -1021.. => y * two_to(k),
        _ => y * two_to(k + 1000) * 9.33263618503218878990e-302,
    }
}
