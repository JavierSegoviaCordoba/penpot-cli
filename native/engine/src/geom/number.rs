// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The numbers of `app.common.math`.

/// `Math.hypot` of V8: it scales by the biggest one and adds with the error of each sum kept apart.
pub fn hypot(a: f64, b: f64) -> f64 {
    let values = [a.abs(), b.abs()];
    let most = max(values[0], values[1]);
    if values.contains(&f64::INFINITY) {
        return f64::INFINITY;
    }
    if most == 0.0 || most.is_nan() {
        return most;
    }
    let (mut sum, mut lost) = (0.0, 0.0);
    for value in values {
        let scaled = value / most;
        let term = scaled * scaled - lost;
        let next = sum + term;
        lost = (next - sum) - term;
        sum = next;
    }
    f64::sqrt(sum) * most
}

/// `Math.min`: a NaN wins, and -0 is less than 0.
pub fn min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a < b || (a == b && a.is_sign_negative()) {
        a
    } else {
        b
    }
}

/// `Math.max`.
pub fn max(a: f64, b: f64) -> f64 {
    -min(-a, -b)
}

/// `max` of ClojureScript with a floor: what is not a number goes on, to be refused later.
pub fn at_least(floor: f64, value: f64) -> f64 {
    if value.is_nan() { value } else { f64::max(floor, value) }
}

/// `almost-zero?`.
pub fn almost_zero(value: f64) -> bool {
    value.abs() < 1e-4
}

/// `round-to-zero`.
pub fn round_to_zero(value: f64) -> f64 {
    if almost_zero(value) { 0.0 } else { value }
}

/// `close?`.
pub fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 0.001
}

/// `mod` of ClojureScript.
pub fn modulo(value: f64, by: f64) -> f64 {
    ((value % by) + by) % by
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_length_of_javascript() {
        assert_eq!(hypot(3.0, 4.0), 5.0);
        assert_eq!(hypot(0.0, -0.0), 0.0);
        // Math.hypot(0.1, 0.3) and Math.hypot(123.456, 0.789) of Node 24.
        assert_eq!(hypot(0.1, 0.3), HYPOTS[0]);
        assert_eq!(hypot(123.456, 0.789), HYPOTS[1]);
    }

    const HYPOTS: [f64; 2] = [0.31622776601683794, 123.45852120044206];

    #[test]
    fn zeros_have_a_sign() {
        assert!(min(0.0, -0.0).is_sign_negative());
        assert!(min(-0.0, 0.0).is_sign_negative());
        assert!(max(-0.0, 0.0).is_sign_positive());
        assert!(max(1.0, f64::NAN).is_nan());
        assert_eq!(modulo(-90.0, 360.0), 270.0);
    }
}
