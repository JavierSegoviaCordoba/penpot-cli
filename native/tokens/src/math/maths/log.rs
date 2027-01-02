// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

use super::{high, with_high};

const TWO_54: f64 = 1.80143985094819840000e+16;
const LN2_HIGH: f64 = 6.93147180369123816490e-01;
const LN2_LOW: f64 = 1.90821492927058770002e-10;
const L1: f64 = 6.666666666666735130e-01;
const L2: f64 = 3.999999999940941908e-01;
const L3: f64 = 2.857142874366239149e-01;
const L4: f64 = 2.222219843214978396e-01;
const L5: f64 = 1.818357216161805012e-01;
const L6: f64 = 1.531383769920937332e-01;
const L7: f64 = 1.479819860511658591e-01;

/// What is not a finite number over zero has its answer at once.
fn at_the_ends(x: f64) -> Option<f64> {
    if x == 0.0 {
        Some(f64::NEG_INFINITY)
    } else if x < 0.0 || x.is_nan() {
        Some(f64::NAN)
    } else {
        x.is_infinite().then_some(x)
    }
}

/// A number with its exponent apart, and with more of it when it has too few bits.
#[expect(clippy::cast_possible_wrap)]
fn apart(x: f64) -> (f64, i32) {
    let (x, k) = if high(x) < 0x0010_0000 { (x * TWO_54, -54) } else { (x, 0) };
    (x, k + (high(x) >> 20) as i32 - 1023)
}

pub fn log(x: f64) -> f64 {
    if let Some(answer) = at_the_ends(x) {
        return answer;
    }
    let (x, k) = apart(x);
    let bits = high(x) & 0x000f_ffff;
    let up = (bits + 0x95f64) & 0x10_0000;
    let f = with_high(x, bits | (up ^ 0x3ff0_0000)) - 1.0;
    let k = f64::from(k) + f64::from(up >> 20);
    if (0x000f_ffff & (2 + bits)) < 3 {
        if f == 0.0 {
            return if k == 0.0 { 0.0 } else { k * LN2_HIGH + k * LN2_LOW };
        }
        let r = f * f * (0.5 - 0.33333333333333333 * f);
        return if k == 0.0 { f - r } else { k * LN2_HIGH - ((r - k * LN2_LOW) - f) };
    }
    let s = f / (2.0 + f);
    let z = s * s;
    let w = z * z;
    let r = z * (L1 + w * (L3 + w * (L5 + w * L7))) + w * (L2 + w * (L4 + w * L6));
    if (0x6147a..=0x6b851).contains(&bits) {
        let half = 0.5 * f * f;
        if k == 0.0 {
            f - (half - s * (half + r))
        } else {
            k * LN2_HIGH - ((half - (s * (half + r) + k * LN2_LOW)) - f)
        }
    } else if k == 0.0 {
        f - s * (f - r)
    } else {
        k * LN2_HIGH - ((s * (f - r) - k * LN2_LOW) - f)
    }
}

pub fn log10(x: f64) -> f64 {
    if let Some(answer) = at_the_ends(x) {
        return answer;
    }
    if x == 1.0 {
        return 0.0;
    }
    let (x, k) = apart(x);
    let less = u32::from(k < 0);
    let y = f64::from(k) + f64::from(less);
    let x = with_high(x, high(x) & 0x000f_ffff | (0x3ff - less) << 20);
    let z = y * 3.69423907715893078616e-13 + std::f64::consts::LOG10_E * log(x);
    z + y * 3.01029995663611771306e-01
}

#[expect(clippy::cast_possible_wrap)]
pub fn log1p(x: f64) -> f64 {
    if x <= -1.0 || x.is_nan() || x.is_infinite() {
        return at_the_ends(x + 1.0).unwrap_or(f64::NAN);
    }
    let size = high(x) & 0x7fff_ffff;
    if size < 0x3e20_0000 {
        return if size < 0x3c90_0000 { x } else { x - x * x * 0.5 };
    }
    // between a bit over -0.3 and a bit over 0.4 there is no exponent to take away
    let is_near = if x > 0.0 { size < 0x3fda_827a } else { size <= 0x3fd2_bec4 };
    let (mut k, mut f, mut bits, mut c) = (0.0, x, 1, 0.0);
    if !is_near {
        let u = if size < 0x4340_0000 { 1.0 + x } else { x };
        let mut exponent = (high(u) >> 20) as i32 - 1023;
        if size < 0x4340_0000 {
            c = if exponent > 0 { 1.0 - (u - x) } else { x - (u - 1.0) } / u;
        }
        bits = high(u) & 0x000f_ffff;
        let u = if bits < 0x6a09e {
            with_high(u, bits | 0x3ff0_0000)
        } else {
            exponent += 1;
            let u = with_high(u, bits | 0x3fe0_0000);
            bits = (0x0010_0000 - bits) >> 2;
            u
        };
        k = f64::from(exponent);
        f = u - 1.0;
    }
    let half = 0.5 * f * f;
    if bits == 0 {
        if f == 0.0 {
            return if k == 0.0 { 0.0 } else { k * LN2_HIGH + (c + k * LN2_LOW) };
        }
        let r = half * (1.0 - 0.66666666666666666 * f);
        return if k == 0.0 { f - r } else { k * LN2_HIGH - ((r - (k * LN2_LOW + c)) - f) };
    }
    let s = f / (2.0 + f);
    let z = s * s;
    let r = z * (L1 + z * (L2 + z * (L3 + z * (L4 + z * (L5 + z * (L6 + z * L7))))));
    if k == 0.0 {
        f - (half - s * (half + r))
    } else {
        k * LN2_HIGH - ((half - (s * (half + r) + (k * LN2_LOW + c))) - f)
    }
}
