// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `gamma` and `factorial` of the library.

use std::f64::consts::{E, PI};

use penpot_sync_engine::geom::sine_cosine;

use super::Stop;
use super::functions::power;
use super::thing::Thing;
use crate::js::number;
use crate::math::maths;

const G: f64 = 4.7421875;
// the digits are the ones of the library, more than a number holds
#[expect(clippy::excessive_precision)]
const P: [f64; 15] = [
    0.99999999999999709182,
    57.156235665862923517,
    -59.597960355475491248,
    14.136097974741747174,
    -0.49191381609762019978,
    0.33994649984811888699e-4,
    0.46523628927048575665e-4,
    -0.98374475304879564677e-4,
    0.15808870322491248884e-3,
    -0.21026444172410488319e-3,
    0.21743961811521264320e-3,
    -0.16431810653676389022e-3,
    0.84418223983852743293e-4,
    -0.26190838401581408670e-4,
    0.36899182659531622704e-5,
];

fn of_whole(n: f64) -> f64 {
    if n <= 0.0 || n > 171.0 {
        return f64::INFINITY;
    }
    let (mut result, mut value) = (n - 1.0, n - 2.0);
    while value > 1.0 {
        result *= value;
        value -= 1.0;
    }
    if result == 0.0 { 1.0 } else { result }
}

/// What is not a number for JavaScript, as a text with one, never goes the way of the whole ones.
fn of(n: f64, is_number: bool) -> f64 {
    if is_number && n.is_finite() && n.fract() == 0.0 {
        return of_whole(n);
    }
    if n < 0.5 {
        return PI / (sine_cosine(PI * n).0 * of(1.0 - n, true));
    }
    if n >= 171.35 {
        return f64::INFINITY;
    }
    if n > 85.0 {
        let (two, three) = (n * n, n * n * n);
        let (four, five) = (three * n, three * n * n);
        return (2.0 * PI / n).sqrt()
            * power(n / E, n)
            * (1.0 + (1.0 / (12.0 * n)) + (1.0 / (288.0 * two)) - (139.0 / (51840.0 * three)) - (571.0 / (2488320.0 * four))
                + (163879.0 / (209018880.0 * five))
                + (5246819.0 / (75246796800.0 * five * n)));
    }
    let n = n - 1.0;
    let x = P[1..].iter().zip(1_u8..).fold(P[0], |x, (p, i)| x + p / (n + f64::from(i)));
    let t = n + G + 0.5;
    (2.0 * PI).sqrt() * power(t, n + 0.5) * maths::exp(-t) * x
}

pub fn gamma(thing: &Thing) -> f64 {
    of(thing.number(), matches!(thing, Thing::Number(_)))
}

/// `gamma(thing + 1)`, where a text gets a 1 at its end.
pub fn factorial(thing: &Thing) -> Result<f64, Stop> {
    if !thing.compares_as_text() {
        return Ok(of(thing.number() + 1.0, true));
    }
    Ok(match thing.to_text() {
        Ok(text) => of(number::number(&(text + "1")), false),
        // the text of a function is not a number
        Err(_) => f64::NAN,
    })
}
