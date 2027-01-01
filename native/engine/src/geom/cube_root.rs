// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `Math.pow(x, 1 / 3)`, the root that Penpot needs to find where a line meets a curve.
//!
//! JavaScript leaves that power to the library of each system, and they do not agree in the last bit: two or three times in
//! ten thousand. That bit decides at times whether a line is cut. So here it is the nearest number to the true one, which is
//! what every library looks for and the same in every computer.

/// How much less 1/3 is as a number than what it should be.
const MISSING: f64 = 1.850371707708594e-17;

/// A number in two parts, the second one with what does not fit in the first one.
#[derive(Clone, Copy)]
struct Two(f64, f64);

fn sum(a: f64, b: f64) -> Two {
    let sum = a + b;
    let part = sum - a;
    Two(sum, (a - (sum - part)) + (b - part))
}

fn product(a: f64, b: f64) -> Two {
    let product = a * b;
    Two(product, a.mul_add(b, -product))
}

/// The power of a number that is not negative.
pub fn cube_root(value: f64) -> f64 {
    if value == 0.0 || !value.is_finite() {
        return value;
    }
    let near = libm::cbrt(value);
    let square = product(near, near);
    let cube = product(square.0, near);
    let left = (value - cube.0) - (cube.1 + square.1 * near);
    let root = sum(near, left / (3.0 * near * near));
    root.0 + (root.1 - MISSING * value.ln() * near)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_number() {
        // With the whole numbers of Python, to 40 digits.
        let roots = [
            (55196080.8677628, 380.74664111809096),
            (0.0009460249734745675, 0.09816745538784762),
            (8.0, 2.0),
        ];
        roots.into_iter().for_each(|(value, root)| assert_eq!(cube_root(value), root));
        assert_eq!(cube_root(0.0), 0.0);
        assert!(cube_root(f64::NAN).is_nan());
    }
}
