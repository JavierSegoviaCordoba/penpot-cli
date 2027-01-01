// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! From the other ways of saying a colour to red, green and blue.

use super::bounds::Part;

pub fn rgb(r: &Part, g: &Part, b: &Part) -> [f64; 3] {
    [r, g, b].map(|part| part.bound(255.0) * 255.0)
}

fn hue(p: f64, q: f64, t: f64) -> f64 {
    let t = if t < 0.0 { t + 1.0 } else { t };
    let t = if t > 1.0 { t - 1.0 } else { t };
    if t < 1.0 / 6.0 {
        p + (q - p) * 6.0 * t
    } else if t < 1.0 / 2.0 {
        q
    } else if t < 2.0 / 3.0 {
        p + (q - p) * (2.0 / 3.0 - t) * 6.0
    } else {
        p
    }
}

pub fn hsl(h: &Part, s: &Part, l: &Part) -> [f64; 3] {
    let (h, s, l) = (h.bound(360.0), s.bound(100.0), l.bound(100.0));
    if s == 0.0 {
        return [l * 255.0; 3];
    }
    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    [hue(p, q, h + 1.0 / 3.0), hue(p, q, h), hue(p, q, h - 1.0 / 3.0)].map(|part| part * 255.0)
}

pub fn hsv(h: &Part, s: &Part, v: &Part) -> [f64; 3] {
    let (h, s, v) = (h.bound(360.0) * 6.0, s.bound(100.0), v.bound(100.0));
    let i = h.floor();
    let f = h - i;
    let p = v * (1.0 - s);
    let q = v * (1.0 - f * s);
    let t = v * (1.0 - (1.0 - f) * s);
    let parts = match (i % 6.0) as u8 {
        0 => [v, t, p],
        1 => [q, v, p],
        2 => [p, v, t],
        3 => [p, q, v],
        4 => [t, p, v],
        _ => [v, p, q],
    };
    parts.map(|part| part * 255.0)
}
