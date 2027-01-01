// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! expr-eval-fork 3.0.3 (MIT): expressions with functions. It is ported to know which texts are an expression and what they give when that is a number.
//! What few would write in a token (lists, texts, assignments, random numbers) is refused when it has to be worked out.

mod functions;
mod parser;
mod run;
mod stream;

use penpot_sync_engine::refused::{Refused, Result};

/// Names that every object of JavaScript has: the library finds them where it looks for its own ones.
const OF_EVERY_OBJECT: [&str; 11] = [
    "constructor",
    "toString",
    "toLocaleString",
    "valueOf",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "__proto__",
    "__defineGetter__",
    "__defineSetter__",
    "__lookup",
];

/// Why there is no value: the library throws an error, and its text is then taken as it is; or it is not ported.
#[derive(Debug, PartialEq)]
enum Stop {
    Thrown,
    Unported(&'static str),
}

/// The number that an expression gives. None when it is not an expression, or what it gives is not a number.
pub fn evaluate(text: &str) -> Result<Option<f64>> {
    if OF_EVERY_OBJECT.iter().any(|name| text.contains(name)) {
        return Err(Refused::new(format!("\"{text}\" has a name of JavaScript")));
    }
    match parser::parse(text).and_then(|steps| run::run(&steps)) {
        Ok(value) => Ok(value),
        Err(Stop::Thrown) => Ok(None),
        Err(Stop::Unported(what)) => Err(Refused::new(format!("\"{text}\" has {what}, and that is not worked out"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_of_expressions() {
        for (text, expected) in [
            ("1 + 2 * 3", 7.0),
            ("-2 ^ 2", -4.0),
            ("2 ^ 3 ^ 2", 512.0),
            ("10 % 4", 2.0),
            ("round(2.5) + max(1, 2, 3)", 6.0),
            ("roundTo(2.34567, 2)", 2.35),
            ("5 > 3 ? 1 : 2", 1.0),
            ("3!", 6.0),
            ("sqrt 16", 4.0),
            ("1 /* a note */ + 1", 2.0),
            ("0x10 + 1", 17.0),
            ("PI", std::f64::consts::PI),
        ] {
            assert_eq!(evaluate(text), Ok(Some(expected)), "{text}");
        }
    }

    #[test]
    fn a_text_is_not_an_expression() {
        for text in [
            "Inter", "#ffffff", "1 +", "{a.b}", "4 * 7rem", "true", "round", "1 2", "", "(1", "a = ", "2 > 1",
        ] {
            assert_eq!(evaluate(text), Ok(None), "{text}");
        }
    }

    #[test]
    fn what_is_not_ported_is_refused() {
        for text in ["random()", "[1, 2]", "'1' + 2", "1; 2", "a = 3", "toString"] {
            assert!(evaluate(text).is_err(), "{text}");
        }
    }
}
