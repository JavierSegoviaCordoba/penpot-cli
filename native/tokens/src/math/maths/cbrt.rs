// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

use super::{high, with_high};

const B1: u32 = 715_094_163;
const B2: u32 = 696_219_795;
const P: [f64; 5] = [
    1.87595182427177009643,
    -1.88497979543377169875,
    1.621429720105354466140,
    -0.758397934778766047437,
    0.145996192886612446982,
];

pub fn cbrt(x: f64) -> f64 {
    let (sign, without) = (high(x) & 0x8000_0000, high(x) & 0x7fff_ffff);
    if without >= 0x7ff0_0000 || x == 0.0 {
        return x + x;
    }
    // five good bits
    let t = if without < 0x0010_0000 {
        let t = with_high(0.0, 0x4350_0000) * x;
        with_high(0.0, sign | ((high(t) & 0x7fff_ffff) / 3 + B2))
    } else {
        with_high(0.0, sign | (without / 3 + B1))
    };
    // 23 of them
    let r = (t * t) * (t / x);
    let t = t * ((P[0] + r * (P[1] + r * P[2])) + ((r * r) * r) * (P[3] + r * P[4]));
    let t = f64::from_bits((t.to_bits() + 0x8000_0000) & 0xffff_ffff_c000_0000);
    // and all
    let r = x / (t * t);
    t + t * ((r - t) / ((t + t) + r))
}
