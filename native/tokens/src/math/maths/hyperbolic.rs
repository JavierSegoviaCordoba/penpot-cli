// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

use std::f64::consts::LN_2;

use libm::expm1;

use super::{exp, high, log, log1p};

/// From here on half of `exp` is too much for a number.
const OVERFLOW: f64 = 710.4758600739439;
const TWO_28: f64 = 268_435_456.0;

pub fn sinh(x: f64) -> f64 {
    let (half, size) = (if x < 0.0 { -0.5 } else { 0.5 }, x.abs());
    if size < 22.0 {
        if size < 3.725290298461914e-9 {
            return x;
        }
        let t = expm1(size);
        return half * if size < 1.0 { 2.0 * t - t * t / (t + 1.0) } else { t + t / (t + 1.0) };
    }
    if size < 709.7822265625 {
        return half * exp(size);
    }
    if size <= OVERFLOW {
        let w = exp(0.5 * size);
        return half * w * w;
    }
    x * 1.0e307
}

pub fn cosh(x: f64) -> f64 {
    let (x, bits) = (x.abs(), high(x) & 0x7fff_ffff);
    if bits < 0x3fd6_2e43 {
        let t = expm1(x);
        let w = 1.0 + t;
        return if bits < 0x3c80_0000 { w } else { 1.0 + (t * t) / (w + w) };
    }
    if bits < 0x4036_0000 {
        let t = exp(x);
        return 0.5 * t + 0.5 / t;
    }
    if bits < 0x4086_2e42 {
        return 0.5 * exp(x);
    }
    if x <= OVERFLOW {
        let w = exp(0.5 * x);
        return 0.5 * w * w;
    }
    // without a number it stays so
    x * f64::INFINITY
}

pub fn tanh(x: f64) -> f64 {
    let size = x.abs();
    if x.is_nan() || size < 1.0 / TWO_28 {
        return x;
    }
    let z = if size >= 22.0 {
        1.0
    } else if size >= 1.0 {
        1.0 - 2.0 / (expm1(2.0 * size) + 2.0)
    } else {
        let t = expm1(-2.0 * size);
        -t / (t + 2.0)
    };
    z.copysign(x)
}

pub fn acosh(x: f64) -> f64 {
    if x < 1.0 {
        f64::NAN
    } else if x >= TWO_28 {
        log(x) + LN_2
    } else if x == 1.0 {
        0.0
    } else if high(x) > 0x4000_0000 {
        log(2.0 * x - 1.0 / (x + (x * x - 1.0).sqrt()))
    } else {
        let t = x - 1.0;
        log1p(t + (2.0 * t + t * t).sqrt())
    }
}

pub fn asinh(x: f64) -> f64 {
    let (size, bits) = (x.abs(), high(x) & 0x7fff_ffff);
    if !x.is_finite() || bits < 0x3e30_0000 {
        return x;
    }
    let w = if bits > 0x41b0_0000 {
        log(size) + LN_2
    } else if bits > 0x4000_0000 {
        log(2.0 * size + 1.0 / ((x * x + 1.0).sqrt() + size))
    } else {
        let t = x * x;
        log1p(size + t / (1.0 + (1.0 + t).sqrt()))
    };
    w.copysign(x)
}

pub fn atanh(x: f64) -> f64 {
    let size = x.abs();
    if size > 1.0 {
        return f64::NAN;
    }
    if size == 1.0 {
        return f64::INFINITY.copysign(x);
    }
    if size < 1.0 / TWO_28 {
        return x;
    }
    let t = size + size;
    let answer = 0.5 * log1p(if size < 0.5 { t + t * size / (1.0 - size) } else { t / (1.0 - size) });
    answer.copysign(x)
}
