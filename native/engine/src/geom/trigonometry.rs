// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `Math.sin` and `Math.cos` of V8, to the last bit: fdlibm as it was written, which is not what `libm` does with its last bit one time in a hundred.

const SINE: [f64; 6] = [
    -1.666_666_666_666_663_2e-1,
    8.333_333_333_322_49e-3,
    -1.984_126_982_985_795e-4,
    2.755_731_370_707_006_8e-6,
    -2.505_076_025_340_686_3e-8,
    1.589_690_995_211_55e-10,
];
const COSINE: [f64; 6] = [
    4.166_666_666_666_66e-2,
    -1.388_888_888_887_411e-3,
    2.480_158_728_947_673e-5,
    -2.755_731_435_139_066_3e-7,
    2.087_572_321_298_175e-9,
    -1.135_964_755_778_819_5e-11,
];

/// Under this, a number is its own sine.
const TINY: u32 = 0x3e40_0000;

/// The sine and the cosine of an angle in radians.
pub fn sine_cosine(angle: f64) -> (f64, f64) {
    if high(angle) <= 0x3fe9_21fb {
        return (near_sine(angle, None), near_cosine(angle, 0.0));
    }
    if !angle.is_finite() {
        return (f64::NAN, f64::NAN);
    }
    let (quarters, rest, tail) = without_quarters(angle);
    let (sine, cosine) = (near_sine(rest, Some(tail)), near_cosine(rest, tail));
    match quarters.rem_euclid(4) {
        0 => (sine, cosine),
        1 => (cosine, -sine),
        2 => (-sine, -cosine),
        _ => (-cosine, sine),
    }
}

/// `Math.atan2`, in degrees. Almost upright is upright for V8 a little before than for `libm`.
pub fn direction(y: f64, x: f64) -> f64 {
    const EXPONENT: u32 = 20;
    let upright = (high(y) >> EXPONENT).saturating_sub(high(x) >> EXPONENT) > 61 && y.is_finite();
    let angle = if upright {
        std::f64::consts::FRAC_PI_2.copysign(y)
    } else {
        libm::atan2(y, x)
    };
    degrees(angle)
}

/// `degrees`, as `goog.math` works it out.
pub fn degrees(radians: f64) -> f64 {
    radians * 180.0 / std::f64::consts::PI
}

/// `radians`, as `goog.math` works it out.
pub fn radians(degrees: f64) -> f64 {
    degrees * std::f64::consts::PI / 180.0
}

/// The upper half of the bits of a number, without its sign.
fn high(number: f64) -> u32 {
    (number.abs().to_bits() >> 32) as u32
}

/// `__kernel_sin`.
fn near_sine(x: f64, tail: Option<f64>) -> f64 {
    if high(x) < TINY {
        return x;
    }
    let z = x * x;
    let v = z * x;
    let r = SINE[1] + z * (SINE[2] + z * (SINE[3] + z * (SINE[4] + z * SINE[5])));
    match tail {
        None => x + v * (SINE[0] + z * r),
        Some(y) => x - ((z * (0.5 * y - v * r) - y) - v * SINE[0]),
    }
}

/// `__kernel_cos`.
fn near_cosine(x: f64, tail: f64) -> f64 {
    let bits = high(x);
    if bits < TINY {
        return 1.0;
    }
    let z = x * x;
    let r = z * (COSINE[0] + z * (COSINE[1] + z * (COSINE[2] + z * (COSINE[3] + z * (COSINE[4] + z * COSINE[5])))));
    if bits < 0x3fd3_3333 {
        return 1.0 - (0.5 * z - (z * r - x * tail));
    }
    let part = if bits > 0x3fe9_0000 {
        0.28125
    } else {
        f64::from_bits(u64::from(bits - 0x0020_0000) << 32)
    };
    (1.0 - part) - ((0.5 * z - part) - (z * r - x * tail))
}

/// How many bits are lost when `rest` is what is left of `whole`.
fn lost(whole: f64, rest: f64) -> u32 {
    (high(whole) >> 20).saturating_sub(high(rest) >> 20)
}

/// `__ieee754_rem_pio2`: how many quarters of a turn there are, and what is left in two parts. It is for angles of less than half a million quarters.
fn without_quarters(x: f64) -> (i64, f64, f64) {
    const FIRST: f64 = 1.570_796_326_734_125_6;
    const FIRST_TAIL: f64 = 6.077_100_506_506_192e-11;
    const SECOND: f64 = 6.077_100_506_303_966e-11;
    const SECOND_TAIL: f64 = 2.022_266_248_795_950_6e-21;
    const THIRD: f64 = 2.022_266_248_711_166_5e-21;
    const THIRD_TAIL: f64 = 8.478_427_660_368_9e-32;
    let size = x.abs();
    let is_one = high(x) < 0x4002_d97c;
    let quarters = if is_one {
        1.0
    } else {
        (size * std::f64::consts::FRAC_2_PI + 0.5).floor()
    };
    let mut rest = size - quarters * FIRST;
    let mut tail = quarters * FIRST_TAIL;
    let next = |rest: &mut f64, tail: &mut f64, part: f64, part_tail: f64| {
        let before = *rest;
        let taken = quarters * part;
        *rest = before - taken;
        *tail = quarters * part_tail - ((before - *rest) - taken);
    };
    let is_near = high(quarters * std::f64::consts::FRAC_PI_2) == high(x);
    if is_one && is_near {
        next(&mut rest, &mut tail, SECOND, SECOND_TAIL);
    } else if (is_near || quarters >= 32.0) && lost(x, rest - tail) > 16 {
        next(&mut rest, &mut tail, SECOND, SECOND_TAIL);
        if lost(x, rest - tail) > 49 {
            next(&mut rest, &mut tail, THIRD, THIRD_TAIL);
        }
    }
    let first = rest - tail;
    let second = (rest - first) - tail;
    if x < 0.0 {
        (-(quarters as i64), -first, -second)
    } else {
        (quarters as i64, first, second)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_numbers_of_v8() {
        // Node 24.
        assert_eq!(sine_cosine(3.0543261909900767), (0.0871557427476582, -0.9961946980917455));
        assert_eq!(sine_cosine(0.0), (0.0, 1.0));
        assert_eq!(sine_cosine(355.0), (-3.014_435_335_948_845e-5, -0.999_999_999_545_659));
        assert_eq!(direction(99.0, -1.4375823064424378e-17), 90.0);
        assert_eq!(radians(180.0), std::f64::consts::PI);
    }
}
