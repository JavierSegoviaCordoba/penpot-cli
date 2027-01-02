// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The functions of numbers that an expression may call.

use penpot_sync_engine::cljs::js::round;
use penpot_sync_engine::geom::sine_cosine;

use crate::js::number;
use crate::math::maths;

/// `Math.pow`: without a number where C gives 1. V8 asks the system for it too, so its last bit is not the same in every computer.
pub fn power(a: f64, b: f64) -> f64 {
    if b.is_nan() || a.abs() == 1.0 && b.is_infinite() {
        f64::NAN
    } else {
        a.powf(b)
    }
}

/// The functions of a number.
pub fn unary(name: &str, n: f64) -> f64 {
    match name {
        "-" => -n,
        "sin" => sine_cosine(n).0,
        "cos" => sine_cosine(n).1,
        "tan" => libm::tan(n),
        "asin" => libm::asin(n),
        "acos" => libm::acos(n),
        "atan" => libm::atan(n),
        "sinh" => maths::sinh(n),
        "cosh" => maths::cosh(n),
        "tanh" => maths::tanh(n),
        "asinh" => maths::asinh(n),
        "acosh" => maths::acosh(n),
        "atanh" => maths::atanh(n),
        "sqrt" => n.sqrt(),
        "cbrt" => maths::cbrt(n),
        "log" | "ln" => maths::log(n),
        "log2" => libm::log2(n),
        "lg" | "log10" => maths::log10(n),
        "expm1" => libm::expm1(n),
        "log1p" => maths::log1p(n),
        "exp" => maths::exp(n),
        "abs" => n.abs(),
        "ceil" => n.ceil(),
        "floor" => n.floor(),
        "round" => round(n),
        "trunc" => n.trunc(),
        "sign" if n != 0.0 && !n.is_nan() => n.signum(),
        // `+`, and the sign of nothing
        _ => n,
    }
}

/// `value.toString().split('e')`, and another exponent.
fn shifted(value: f64, by: f64) -> f64 {
    let text = number::to_text(value);
    let (digits, exponent) = text.split_once('e').map_or((text.as_str(), 0.0), |(d, e)| (d, number::number(e)));
    number::number(&format!("{digits}e{}", number::to_text(exponent + by)))
}

pub fn round_to(value: f64, digits: f64) -> f64 {
    if digits == 0.0 {
        return round(value);
    }
    if value.is_nan() || digits.fract() != 0.0 || !digits.is_finite() {
        return f64::NAN;
    }
    shifted(round(shifted(value, digits)), -digits)
}

/// The least, or with `most` the most: without a number when one of them is not, and -0 is less than 0.
pub fn limit(given: impl Iterator<Item = f64>, most: bool) -> f64 {
    let start = if most { f64::NEG_INFINITY } else { f64::INFINITY };
    given.fold(start, |a, b| {
        if a.is_nan() || b.is_nan() {
            f64::NAN
        } else if (b.total_cmp(&a).is_gt()) == most {
            b
        } else {
            a
        }
    })
}

/// `Math.hypot` of V8, with what each sum loses.
pub fn hypot(given: &[f64]) -> f64 {
    if given.iter().any(|n| n.is_infinite()) {
        return f64::INFINITY;
    }
    let most = limit(given.iter().map(|n| n.abs()).chain([0.0]), true);
    if most.is_nan() || most == 0.0 {
        return most;
    }
    let (mut sum, mut lost) = (0.0, 0.0);
    for n in given {
        let n = n.abs() / most;
        let more = n * n - lost;
        let next = sum + more;
        lost = (next - sum) - more;
        sum = next;
    }
    f64::sqrt(sum) * most
}
