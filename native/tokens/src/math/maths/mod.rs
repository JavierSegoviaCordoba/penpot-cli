// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The functions of `Math` whose last bit is not the one of `libm`, as V8 has them (src/base/ieee754.cc, V8 13.6).
//!
//! It is adapted from fdlibm (<http://www.netlib.org/fdlibm>):
//!
//! Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved.
//! Developed at SunSoft, a Sun Microsystems, Inc. business. Permission to use, copy, modify, and distribute this software is freely granted,
//! provided that this notice is preserved.
//!
//! The original source code covered by the above license has been modified significantly by Google Inc.
//! Copyright 2016 the V8 project authors. All rights reserved.

// the digits are the ones of the source, more than a number holds
#![expect(clippy::excessive_precision)]

mod cbrt;
mod exp;
mod hyperbolic;
mod log;

pub use cbrt::cbrt;
pub use exp::exp;
pub use hyperbolic::{acosh, asinh, atanh, cosh, sinh, tanh};
pub use log::{log, log1p, log10};

/// The first half of the bits of a number.
fn high(x: f64) -> u32 {
    (x.to_bits() >> 32) as u32
}

fn with_high(x: f64, high: u32) -> f64 {
    f64::from_bits(u64::from(high) << 32 | x.to_bits() & 0xffff_ffff)
}

/// 2 raised to a number that is not too small.
fn two_to(k: i32) -> f64 {
    f64::from_bits(u64::from((0x3ff + k).unsigned_abs()) << 52)
}
