// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The functions that an expression may call. `libm` has the same ones that browsers use; what is left of a difference goes away with the four decimals.

use penpot_sync_engine::cljs::js::round;
use penpot_sync_engine::geom::sine_cosine;

use super::Stop;
use crate::js::number;

/// `Math.pow`: without a number where C gives 1.
pub fn power(a: f64, b: f64) -> f64 {
    if b.is_nan() || a.abs() == 1.0 && b.is_infinite() {
        f64::NAN
    } else {
        a.powf(b)
    }
}

fn factorial(n: f64) -> Result<f64, Stop> {
    gamma(n + 1.0)
}

fn gamma(n: f64) -> Result<f64, Stop> {
    if !n.is_finite() || n.fract() != 0.0 {
        return Err(Stop::Unported("the factorial of a number that is not whole"));
    }
    if n <= 0.0 || n > 171.0 {
        return Ok(f64::INFINITY);
    }
    let (mut result, mut value) = (n - 1.0, n - 2.0);
    while value > 1.0 {
        result *= value;
        value -= 1.0;
    }
    Ok(if result == 0.0 { 1.0 } else { result })
}

pub fn unary(name: &str, n: f64) -> Result<f64, Stop> {
    Ok(match name {
        "-" => -n,
        "+" => n,
        "!" => factorial(n)?,
        "sin" => sine_cosine(n).0,
        "cos" => sine_cosine(n).1,
        "tan" => libm::tan(n),
        "asin" => libm::asin(n),
        "acos" => libm::acos(n),
        "atan" => libm::atan(n),
        "sinh" => libm::sinh(n),
        "cosh" => libm::cosh(n),
        "tanh" => libm::tanh(n),
        "asinh" => libm::asinh(n),
        "acosh" => libm::acosh(n),
        "atanh" => libm::atanh(n),
        "sqrt" => n.sqrt(),
        "cbrt" => libm::cbrt(n),
        "log" | "ln" => libm::log(n),
        "log2" => libm::log2(n),
        "lg" | "log10" => libm::log10(n),
        "expm1" => libm::expm1(n),
        "log1p" => libm::log1p(n),
        "exp" => libm::exp(n),
        "abs" => n.abs(),
        "ceil" => n.ceil(),
        "floor" => n.floor(),
        "round" => round(n),
        "trunc" => n.trunc(),
        "sign" => {
            if n == 0.0 || n.is_nan() {
                n
            } else {
                n.signum()
            }
        }
        _ => return Err(Stop::Unported("a function")),
    })
}

/// `value.toString().split('e')`, and another exponent.
fn shifted(value: f64, by: f64) -> f64 {
    let text = number::to_text(value);
    let (digits, exponent) = text.split_once('e').map_or((text.as_str(), 0.0), |(d, e)| (d, number::number(e)));
    number::number(&format!("{digits}e{}", number::to_text(exponent + by)))
}

fn round_to(value: f64, digits: f64) -> f64 {
    if digits == 0.0 {
        return round(value);
    }
    if value.is_nan() || digits.fract() != 0.0 || !digits.is_finite() {
        return f64::NAN;
    }
    shifted(round(shifted(value, digits)), -digits)
}

pub fn call(name: &str, given: &[f64]) -> Result<f64, Stop> {
    let several = |start: f64, f: fn(f64, f64) -> f64| {
        if given.iter().any(|n| n.is_nan()) {
            f64::NAN
        } else {
            given.iter().copied().fold(start, f)
        }
    };
    Ok(match (name, given) {
        ("min", _) => several(f64::INFINITY, f64::min),
        ("max", _) => several(f64::NEG_INFINITY, f64::max),
        ("pow", [a, b, ..]) => power(*a, *b),
        ("atan2", [a, b, ..]) => libm::atan2(*a, *b),
        ("hypot" | "pyt", _) => several(0.0, libm::hypot),
        ("fac", [n, ..]) => factorial(*n)?,
        ("gamma", [n, ..]) => gamma(*n)?,
        ("roundTo", [value]) => round(*value),
        ("roundTo", [value, digits, ..]) => round_to(*value, *digits),
        ("random", _) => return Err(Stop::Unported("a random number")),
        (_, [n, ..]) => return unary(name, *n),
        _ => return Err(Stop::Unported("a function without what it needs")),
    })
}
