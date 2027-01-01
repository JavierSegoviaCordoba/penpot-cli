// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Where a layer is, in little room. Most layers have the same numbers many times: `:x` and `:y` are the ones of their `:selrect`,
//! its far side is the near one and the size, and `:points` are its corners. What gives exactly the same bits is worked out when it is asked for.

use super::Value;
use super::records::{Point, Rect, bits};
use crate::cljs::{Keyword, kw};

/// The attributes that are kept here.
pub const KEYS: [Keyword; 6] = [kw::X, kw::Y, kw::WIDTH, kw::HEIGHT, kw::SELRECT, kw::POINTS];
const PLACE: [Keyword; 4] = [kw::X, kw::Y, kw::WIDTH, kw::HEIGHT];

#[derive(Clone, Debug)]
pub struct Geometry {
    /// `:x`, `:y`, `:width` and `:height` of `:selrect`.
    near: [f64; 4],
    /// `:x2` and `:y2`, when they are not the sum.
    far: Option<Box<[f64; 2]>>,
    points: Points,
    /// Whether the layer itself has the same four numbers.
    has_place: bool,
}

#[derive(Clone, Debug)]
enum Points {
    Corners,
    Other(Box<[Point; 4]>),
    Apart,
}

/// The values of `KEYS`, in that order. `None` is an attribute that is not there.
pub type Plain = [Option<Value>; 6];

impl Geometry {
    /// Takes out of `plain` what fits. What is left there has to be kept as it is.
    pub fn pack(plain: &mut Plain) -> Option<Self> {
        let Some(Value::Rect(rect)) = &plain[4] else { return None };
        let rect = **rect;
        if bits([rect.x1, rect.y1]) != bits([rect.x, rect.y]) {
            return None;
        }
        let near = [rect.x, rect.y, rect.width, rect.height];
        let far = [rect.x2, rect.y2];
        let sum = [rect.x + rect.width, rect.y + rect.height];
        let same = |(value, number): (&Option<Value>, &f64)| matches!(value, Some(Value::Number(n)) if n.to_bits() == number.to_bits());
        let has_place = plain.iter().zip(&near).all(same);
        if has_place {
            plain[..4].fill(None);
        }
        let points = match plain[5].as_ref().and_then(four_points) {
            None => Points::Apart,
            Some(points) => {
                plain[5] = None;
                let corners = corners(&rect);
                if points.iter().zip(&corners).all(|(a, b)| a.same_bits(b)) {
                    Points::Corners
                } else {
                    Points::Other(Box::new(points))
                }
            }
        };
        plain[4] = None;
        Some(Self {
            near,
            far: (bits(far) != bits(sum)).then(|| Box::new(far)),
            points,
            has_place,
        })
    }

    pub fn rect(&self) -> Rect {
        let [x, y, width, height] = self.near;
        let [x2, y2] = self.far.as_deref().copied().unwrap_or([x + width, y + height]);
        Rect {
            x,
            y,
            width,
            height,
            x1: x,
            y1: y,
            x2,
            y2,
        }
    }

    pub fn points(&self) -> Option<[Point; 4]> {
        match &self.points {
            Points::Corners => Some(corners(&self.rect())),
            Points::Other(points) => Some(**points),
            Points::Apart => None,
        }
    }

    /// `None` when the attribute is not kept here.
    pub fn get(&self, key: Keyword) -> Option<Value> {
        if key == kw::SELRECT {
            Some(self.rect().into())
        } else if key == kw::POINTS {
            self.points().map(|points| Value::vector(points.map(Value::from).into()))
        } else {
            let at = PLACE.iter().position(|known| *known == key)?;
            self.has_place.then(|| self.near[at].into())
        }
    }
}

fn four_points(value: &Value) -> Option<[Point; 4]> {
    let Value::Vector(items) = value else { return None };
    let [a, b, c, d] = &items[..] else { return None };
    Some([a.as_point()?, b.as_point()?, c.as_point()?, d.as_point()?])
}

/// `app.common.geom.rect/rect->points`.
fn corners(rect: &Rect) -> [Point; 4] {
    [
        Point::new(rect.x1, rect.y1),
        Point::new(rect.x2, rect.y1),
        Point::new(rect.x2, rect.y2),
        Point::new(rect.x1, rect.y2),
    ]
}
