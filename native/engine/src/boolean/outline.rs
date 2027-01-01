// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `calc-bool-content` and `app.common.types.path.shape-to-path`: each layer as a path, and all of them made one.

use super::pair::{Kind, join};
use crate::cljs::{Uuid, kw};
use crate::geom::number::almost_zero;
use crate::geom::transform_content;
use crate::model::Objects;
use crate::model::tree::is_kind;
use crate::path::{Segment, flipped, read, write};
use crate::refused::{Refused, Result};
use crate::value::{Matrix, Point, Shape, Value};

/// How far the handles of a quarter of a circle are, `bezier-circle-c`.
const ROUND: f64 = 0.551915024494;

/// The lines of a boolean as Penpot works them out when it has no renderer.
pub fn outline(boolean: &Shape, objects: &Objects) -> Result<Value> {
    let mut contents = Vec::new();
    for child in children(boolean, objects) {
        let child = child?;
        if !child.has(kw::HIDDEN) && !is_kind(child, kw::SVG_RAW) {
            contents.push(lines(child, objects)?);
        }
    }
    Ok(write(&all_in_one(boolean, contents)?))
}

fn children<'a>(shape: &'a Shape, objects: &'a Objects) -> impl Iterator<Item = Result<&'a Shape>> {
    let find = |id: &Uuid| {
        objects
            .get(*id)
            .map(AsRef::as_ref)
            .ok_or_else(|| Refused::new("a layer of a boolean is not in the page"))
    };
    shape.children().iter().map(find)
}

/// `calculate-content`.
fn all_in_one(boolean: &Shape, contents: Vec<Vec<Segment>>) -> Result<Vec<Segment>> {
    let mut contents = contents.into_iter();
    let mut all = contents.next().unwrap_or_default();
    for content in contents {
        all = join(kind(boolean)?, &all, &content)?;
    }
    Ok(all)
}

fn kind(boolean: &Shape) -> Result<Kind> {
    match boolean.get(kw::BOOL_TYPE).as_keyword().map(|kind| kind.name()) {
        Some("union") => Ok(Kind::Union),
        Some("difference") => Ok(Kind::Difference),
        Some("intersection") => Ok(Kind::Intersection),
        Some("exclude") => Ok(Kind::Exclude),
        _ => Err(Refused::new("a boolean of a kind that Penpot does not have")),
    }
}

/// The `:content` of `convert-to-path`.
fn lines(shape: &Shape, objects: &Objects) -> Result<Vec<Segment>> {
    match shape.kind().map(|kind| kind.name()) {
        Some("group" | "frame") => {
            let mut all = Vec::new();
            for child in children(shape, objects) {
                let child = child?;
                if !is_kind(child, kw::SVG_RAW) {
                    all.extend(lines(child, objects)?);
                }
            }
            read(&write(&all))
        }
        Some("bool") => {
            let contents: Result<Vec<_>> = children(shape, objects).map(|child| lines(child?, objects)).collect();
            read(&write(&all_in_one(shape, contents?)?))
        }
        Some("circle") => placed(shape, &circle(size(shape)?)),
        Some("rect" | "image" | "text") => placed(shape, &rectangle(shape, size(shape)?)),
        Some("path") => read(&shape.get(kw::CONTENT)),
        _ => Err(Refused::new("a boolean has a layer that cannot be a path")),
    }
}

fn size(shape: &Shape) -> Result<[f64; 4]> {
    let [Some(x), Some(y), Some(width), Some(height)] = [kw::X, kw::Y, kw::WIDTH, kw::HEIGHT].map(|key| shape.get(key).as_number()) else {
        return Err(Refused::new("a layer of a boolean has no size"));
    };
    Ok([x, y, width, height])
}

/// With the turn and the flips that the layer has.
fn placed(shape: &Shape, content: &[Segment]) -> Result<Vec<Segment>> {
    let turn = flipped(shape, shape.get(kw::TRANSFORM).as_matrix().unwrap_or(Matrix::UNIT));
    let selrect = shape.selrect().ok_or_else(|| Refused::new("a layer of a boolean has no size"))?;
    read(&transform_content(&write(content), &turn.around(selrect.center()))?)
}

/// `circle->path`.
fn circle([x, y, width, height]: [f64; 4]) -> Vec<Segment> {
    let (middle_x, middle_y) = (x + width / 2.0, y + height / 2.0);
    let (near_x, far_x) = handles(x, width);
    let (near_y, far_y) = handles(y, height);
    let top = Point::new(middle_x, y);
    let right = Point::new(x + width, middle_y);
    let bottom = Point::new(middle_x, y + height);
    let left = Point::new(x, middle_y);
    vec![
        Segment::start(top),
        Segment::curve(right, Point::new(far_x, top.y), Point::new(right.x, near_y)),
        Segment::curve(bottom, Point::new(right.x, far_y), Point::new(far_x, bottom.y)),
        Segment::curve(left, Point::new(near_x, bottom.y), Point::new(left.x, far_y)),
        Segment::curve(top, Point::new(left.x, near_y), Point::new(near_x, top.y)),
    ]
}

fn handles(from: f64, size: f64) -> (f64, f64) {
    (from + size / 2.0 * (1.0 - ROUND), from + size / 2.0 * (1.0 + ROUND))
}

/// `rect->path`.
fn rectangle(shape: &Shape, [x, y, width, height]: [f64; 4]) -> Vec<Segment> {
    let [r1, r2, r3, r4] = radii(shape, width, height);
    let (right, bottom) = (width + x, height + y);
    let sides = [
        (Point::new(x, y + r1), Point::new(x + r1, y)),
        (Point::new(right + -r2, y), Point::new(right, y + r2)),
        (Point::new(right, bottom + -r3), Point::new(right + -r3, bottom)),
        (Point::new(x + r4, bottom), Point::new(x, bottom + -r4)),
    ];
    let mut all = vec![Segment::start(sides[0].0)];
    for (corner, (from, to)) in sides.into_iter().enumerate() {
        if corner > 0 {
            all.push(Segment::line(from));
        }
        if from != to {
            all.push(round(corner, from, to, [r1, r2, r3, r4][corner]));
        }
    }
    all.push(Segment::line(sides[0].0));
    all
}

/// `make-corner-arc`, from the one at the top left and as a clock goes.
fn round(corner: usize, from: Point, to: Point, radius: f64) -> Segment {
    let (x, y) = match corner {
        0 => (from.x, from.y - radius),
        1 => (from.x - radius, from.y),
        2 => (to.x - radius, to.y - 2.0 * radius),
        _ => (to.x, to.y - radius),
    };
    let (near_x, far_x) = handles(x, radius * 2.0);
    let (near_y, far_y) = handles(y, radius * 2.0);
    let (one, two) = match corner {
        0 => (Point::new(from.x, near_y), Point::new(near_x, to.y)),
        1 => (Point::new(far_x, from.y), Point::new(to.x, near_y)),
        2 => (Point::new(from.x, far_y), Point::new(far_x, to.y)),
        _ => (Point::new(near_x, from.y), Point::new(to.x, far_y)),
    };
    Segment::curve(to, one, two)
}

/// `shape-corners-1` and `shape-corners-4`.
fn radii(shape: &Shape, width: f64, height: f64) -> [f64; 4] {
    let found = [kw::R1, kw::R2, kw::R3, kw::R4].map(|key| shape.get(key).as_number());
    let all = found.map(|radius| radius.unwrap_or(0.0));
    if found.iter().all(|radius| *radius == found[0]) {
        let radius = all[0];
        if almost_zero(radius) {
            return [0.0; 4];
        }
        return fitted(all, [width / (2.0 * radius), height / (2.0 * radius)].map(|share| (share, 2.0 * radius)));
    }
    if found.contains(&None) {
        return all;
    }
    let [r1, r2, r3, r4] = all;
    fitted(
        all,
        [(width, r1 + r2), (height, r2 + r3), (width, r3 + r4), (height, r4 + r1)].map(|(side, sum)| (side / sum, sum)),
    )
}

/// `fix-radius`: the corners of a side are not longer than it. Each share comes with what it was divided by.
fn fitted<const N: usize>(radii: [f64; 4], shares: [(f64, f64); N]) -> [f64; 4] {
    let share = shares.into_iter().fold(1.0, |least, (share, by)| {
        let share = if almost_zero(by) { f64::INFINITY } else { share };
        if least < share { least } else { share }
    });
    if share < 1.0 { radii.map(|radius| radius * share) } else { radii }
}
