// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `app.common.types.modifiers`: a list of moves, resizes and turns, in order. The ones of the parent do not go to the layers inside.

use super::number::{almost_zero, at_least, close, modulo};
use super::transform::apply_transform;
use crate::cljs::kw;
use crate::model::tree::is_root;
use crate::refused::{Refused, Result};
use crate::value::{Matrix, Point, Rect, Shape};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Resize {
    pub by: Point,
    pub origin: Point,
    pub transform: Option<Matrix>,
    pub inverse: Option<Matrix>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Operation {
    Move(Point),
    Resize(Resize),
    Turn {
        center: Point,
        /// In degrees.
        angle: f64,
    },
}

/// With its place among all of them.
type Ordered = (u32, Operation);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Modifiers {
    last: u32,
    parent: Vec<Ordered>,
    child: Vec<Ordered>,
}

/// `move-vec?`.
fn moves(by: Point) -> bool {
    !by.almost_zero()
}

/// `resize-vec?`.
fn resizes(by: Point) -> bool {
    !almost_zero(by.x - 1.0) || !almost_zero(by.y - 1.0)
}

fn checked(by: Point) -> Result<Point> {
    let refuse = || Refused::new("a layer would move or grow by something that is not a number");
    by.is_finite().then_some(by).ok_or_else(refuse)
}

impl Resize {
    /// `mergeable-resize?`.
    fn goes_with(&self, other: &Self) -> bool {
        let same = |a: Option<Matrix>, b: Option<Matrix>| a.unwrap_or(Matrix::UNIT).close(&b.unwrap_or(Matrix::UNIT));
        self.origin.close(other.origin) && same(self.transform, other.transform) && same(self.inverse, other.inverse)
    }

    /// `transform-resize!`.
    fn matrix(&self) -> Matrix {
        let origin = self.inverse.map_or(self.origin, |inverse| self.origin.transform(&inverse));
        let turned = self.transform.map_or(Matrix::UNIT, |transform| Matrix::UNIT.times(&transform));
        let resized = turned
            .times(&Matrix::translation(origin))
            .times(&Matrix::scaling(self.by))
            .times(&Matrix::translation(origin.negate()));
        self.inverse.map_or(resized, |inverse| resized.times(&inverse))
    }
}

/// `transform-rotate!`. The sine and the cosine are the ones of V8, which are not the ones of every system.
fn turned(center: Point, angle: f64) -> Matrix {
    let radians = angle * std::f64::consts::PI / 180.0;
    let (sine, cosine) = (libm::sin(radians), libm::cos(radians));
    Matrix::UNIT
        .times(&Matrix::translation(center))
        .times(&Matrix::new(cosine, sine, -sine, cosine, 0.0, 0.0))
        .times(&Matrix::translation(center.negate()))
}

/// `maybe-add-move` and `maybe-add-resize`: two of the same in a row are one, and nothing when it takes the other back.
fn add_merging(operations: &mut Vec<Ordered>, (order, operation): Ordered) {
    let merged = match (operations.last().map(|(_, last)| *last), operation) {
        (Some(Operation::Move(a)), Operation::Move(b)) => {
            let by = a.plus(b);
            Some((Operation::Move(by), moves(by)))
        }
        (Some(Operation::Resize(a)), Operation::Resize(b)) if a.goes_with(&b) => {
            let by = Point::new(a.by.x * b.by.x, a.by.y * b.by.y);
            Some((Operation::Resize(Resize { by, ..a }), resizes(by)))
        }
        _ => None,
    };
    match merged {
        None => operations.push((order, operation)),
        Some((merged, true)) => {
            if let Some(last) = operations.last_mut() {
                last.1 = merged;
            }
        }
        Some((_, false)) => drop(operations.pop()),
    }
}

/// `concat-geometry`.
fn concat(operations: &mut Vec<Ordered>, other: &[Ordered], after: u32, merge: bool) {
    let merge = merge && !operations.is_empty();
    for (order, operation) in other {
        let moved = (order + after, *operation);
        if merge {
            add_merging(operations, moved);
        } else {
            operations.push(moved);
        }
    }
}

impl Modifiers {
    /// `move`.
    pub fn with_move(mut self, by: Point) -> Result<Self> {
        self.last += 1;
        if moves(checked(by)?) {
            add_merging(&mut self.child, (self.last, Operation::Move(by)));
        }
        Ok(self)
    }

    /// `resize`.
    pub fn with_resize(mut self, resize: Resize) -> Result<Self> {
        self.last += 1;
        if resizes(checked(resize.by)?) {
            add_merging(&mut self.child, (self.last, Operation::Resize(resize)));
        }
        Ok(self)
    }

    /// `rotation`.
    pub fn with_turn(mut self, center: Point, angle: f64) -> Result<Self> {
        if !angle.is_finite() {
            return Err(Refused::new("a layer would turn by something that is not a number"));
        }
        self.last += 1;
        if !close(angle, 0.0) {
            self.child.push((
                self.last,
                Operation::Turn {
                    center: checked(center)?,
                    angle,
                },
            ));
        }
        Ok(self)
    }

    /// `move-parent`.
    pub fn with_move_of_parent(mut self, by: Point) -> Result<Self> {
        self.last += 1;
        if moves(checked(by)?) {
            add_merging(&mut self.parent, (self.last, Operation::Move(by)));
        }
        Ok(self)
    }

    /// `resize-parent`.
    pub fn with_resize_of_parent(mut self, resize: Resize) -> Result<Self> {
        self.last += 1;
        if resizes(checked(resize.by)?) {
            add_merging(&mut self.parent, (self.last, Operation::Resize(resize)));
        }
        Ok(self)
    }

    /// `add-modifiers`.
    pub fn with(mut self, other: &Self) -> Self {
        let merge_child = other.parent.is_empty() && self.parent.is_empty();
        let merge_parent = other.child.is_empty() && self.child.is_empty();
        concat(&mut self.child, &other.child, self.last, merge_child);
        concat(&mut self.parent, &other.parent, self.last, merge_parent);
        self.last += other.last;
        self
    }

    /// `select-child`.
    pub fn of_child(&self) -> Self {
        Self {
            parent: Vec::new(),
            ..self.clone()
        }
    }

    /// `select-parent`.
    pub fn of_parent(&self) -> Self {
        Self {
            child: Vec::new(),
            ..self.clone()
        }
    }

    /// `change-size`: a side that is not given stays.
    pub fn change_size(shape: &Shape, width: Option<f64>, height: Option<f64>) -> Result<Self> {
        let now = size(shape)?;
        let by = Point::new(width.unwrap_or(now.width) / now.width, height.unwrap_or(now.height) / now.height);
        Self::default().with_resize(resize_of(shape, by)?)
    }

    /// The first half of `follow-parent-modifiers` in `app.common.logic.libraries`: what happened to a parent.
    pub fn between(before: &Shape, after: &Shape) -> Result<Self> {
        let (Some(old), Some(new)) = (before.selrect(), after.selrect()) else {
            return Err(Refused::new("a layer has no size"));
        };
        let by = Point::new(new.width / at_least(0.01, old.width), new.height / at_least(0.01, old.height));
        Self::default()
            .with_resize(resize_of(before, by)?)?
            .with_move(first_corner(after)?.minus(first_corner(before)?))
    }

    pub fn is_empty(&self) -> bool {
        self.child.is_empty() && self.parent.is_empty()
    }

    /// `child-modifiers?`.
    pub fn reach_children(&self) -> bool {
        !self.child.is_empty()
    }

    /// `only-move?`.
    pub fn only_moves(&self) -> bool {
        let mut all = self.child.iter().chain(&self.parent);
        all.all(|(_, operation)| matches!(operation, Operation::Move(_)))
    }

    /// `modifiers->transform`.
    pub fn matrix(&self) -> Matrix {
        let mut all: Vec<Ordered> = self.parent.iter().chain(&self.child).copied().collect();
        all.sort_by_key(|(order, _)| *order);
        all.into_iter().fold(Matrix::UNIT, |matrix, (_, operation)| {
            let next = match operation {
                Operation::Move(by) => Matrix::translation(by),
                Operation::Resize(resize) => resize.matrix(),
                Operation::Turn { center, angle } => turned(center, angle),
            };
            next.times(&matrix)
        })
    }

    /// `transform-shape`, with the `:rotation` of `apply-modifier`.
    pub fn apply(&self, shape: &mut Shape) -> Result<()> {
        if self.is_empty() || is_root(shape) {
            return Ok(());
        }
        apply_transform(shape, &self.matrix())?;
        for (_, operation) in &self.child {
            if let Operation::Turn { angle, .. } = operation {
                let now = shape.get(kw::ROTATION).as_number().unwrap_or(0.0);
                shape.set(kw::ROTATION, modulo(now + angle, 360.0));
            }
        }
        Ok(())
    }
}

/// From the corner and with the turn of a layer.
fn resize_of(shape: &Shape, by: Point) -> Result<Resize> {
    Ok(Resize {
        by,
        origin: first_corner(shape)?,
        transform: shape.get(kw::TRANSFORM).as_matrix(),
        inverse: shape.get(kw::TRANSFORM_INVERSE).as_matrix(),
    })
}

fn first_corner(shape: &Shape) -> Result<Point> {
    let corner = shape.points().and_then(|points| points.first().copied());
    corner.ok_or_else(|| Refused::new("a layer has no corners"))
}

fn size(shape: &Shape) -> Result<Rect> {
    let measurable = |rect: &Rect| [rect.width, rect.height].iter().all(|side| *side > 0.0 && *side <= 2_147_483_647.0);
    let selrect = shape.selrect().filter(measurable);
    selrect.ok_or_else(|| Refused::new("a layer has a size that cannot be used"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resize(by: f64) -> Resize {
        Resize {
            by: Point::new(by, 1.0),
            origin: Point::new(10.0, 10.0),
            transform: None,
            inverse: None,
        }
    }

    #[test]
    fn what_is_taken_back_is_nothing() {
        let moved = Modifiers::default().with_move(Point::new(3.0, 0.0)).unwrap();
        assert!(moved.clone().with_move(Point::new(-3.0, 0.0)).unwrap().is_empty());
        let grown = moved.with_resize(resize(2.0)).unwrap();
        assert!(!grown.only_moves());
        assert!(grown.with_resize(resize(0.5)).unwrap().only_moves());
    }

    #[test]
    fn a_turn_goes_around_its_center_and_is_never_merged() {
        let once = Modifiers::default().with_turn(Point::new(10.0, 10.0), 90.0).unwrap();
        let back = once.clone().with_turn(Point::new(10.0, 10.0), -90.0).unwrap();
        let moved = Point::new(20.0, 10.0).transform(&once.matrix());
        assert!(moved.close(Point::new(10.0, 20.0)));
        assert!(!once.only_moves() && once.reach_children());
        assert!(!back.is_empty());
        assert!(Modifiers::default().with_turn(Point::new(0.0, 0.0), 0.0).unwrap().is_empty());
    }

    #[test]
    fn one_after_the_other() {
        let first = Modifiers::default().with_resize(resize(2.0)).unwrap();
        let both = first.with(&Modifiers::default().with_move(Point::new(5.0, 0.0)).unwrap());
        assert_eq!(Point::new(20.0, 10.0).transform(&both.matrix()), Point::new(35.0, 10.0));
        assert!(Modifiers::default().with_move(Point::new(f64::NAN, 0.0)).is_err());
    }
}
