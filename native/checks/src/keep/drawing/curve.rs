// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Where a curve turns back. From `app.common.types.path.helpers`.

use penpot_sync_engine::geom::number::almost_zero;
use penpot_sync_engine::value::Point;

/// `solve-roots*` of `a*t2 + b*t + c`. Without a solution it may be a NaN, that is in no range.
fn roots(a: f64, b: f64, c: f64) -> Vec<f64> {
    let root = (b * b - 4.0 * a * c).sqrt();
    match (almost_zero(a), almost_zero(b)) {
        (true, true) => Vec::new(),
        (true, false) => vec![-c / b],
        _ => vec![(-b + root) / (2.0 * a), (-b - root) / (2.0 * a)],
    }
}

/// The places of the curve, from 0 to 1, where one of its sides turns back.
fn turns([c0, c1, c2, c3]: [f64; 4]) -> Vec<f64> {
    let a = -3.0 * c0 + 9.0 * c1 + -9.0 * c2 + 3.0 * c3;
    let b = 6.0 * c0 + -12.0 * c1 + 6.0 * c2;
    let c = 3.0 * c1 + -3.0 * c0;
    roots(a, b, c)
}

/// `calculate-curve-extremities`.
pub fn extremities(from: Point, to: Point, first: Point, second: Point) -> impl Iterator<Item = Point> {
    let (x, y) = ([from.x, first.x, second.x, to.x], [from.y, first.y, second.y, to.y]);
    let all = turns(x).into_iter().chain(turns(y)).filter(|t| *t > 0.01 && *t < 0.99);
    all.map(move |t| {
        let (t2, t3) = (t * t, t * t * t);
        let parts = [-t3 + 3.0 * t2 + -3.0 * t + 1.0, 3.0 * t3 + -6.0 * t2 + 3.0 * t, -3.0 * t3 + 3.0 * t2, t3];
        let at = |side: [f64; 4]| side[0] * parts[0] + side[1] * parts[1] + side[2] * parts[2] + side[3] * parts[3];
        Point::new(at(x), at(y))
    })
}
