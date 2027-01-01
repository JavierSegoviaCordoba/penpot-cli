// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! postcss-calc-ast-parser 0.1.6 (MIT): maths with units, as `4 * 7rem`. Only the number that they give matters here.

mod parser;
mod reduce;
mod tokens;

pub fn evaluate(text: &str) -> Option<f64> {
    reduce::root(&parser::parse(text)).map(|n| n.value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maths_with_units() {
        for (text, expected) in [
            ("4 * 7rem", Some(28.0)),
            ("1rem + 2rem", Some(3.0)),
            ("1rem + 2em", None),
            ("1rem + 2", None),
            ("(1rem + 2rem) * 3", Some(9.0)),
            ("calc(10% / 4)", Some(2.5)),
            ("-1rem", Some(-1.0)),
            ("Inter", None),
            ("1rem 2rem", None),
            ("#fff", None),
        ] {
            assert_eq!(evaluate(text), expected, "{text}");
        }
    }

    #[test]
    fn two_sums_after_a_product_are_done_from_the_end() {
        assert_eq!(evaluate("10rem - 2rem * 1 - 3rem"), Some(11.0));
    }
}
