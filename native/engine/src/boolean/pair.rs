// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `content-bool-pair`: two paths made one.

use super::cut::cut;
use super::inside::{Region, is_drawn, is_over};
use super::subpaths::{close_subpaths, is_clockwise, reversed};
use super::tidy::{with_moves, without_closes, without_repeated};
use crate::path::{NO_SIZE, Segment, extent, with_previous};
use crate::refused::Result;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Union,
    Difference,
    Intersection,
    Exclude,
}

pub fn join(kind: Kind, one: &[Segment], other: &[Segment]) -> Result<Vec<Segment>> {
    let same_way = is_clockwise(one) == is_clockwise(other);
    let one = with_previous(without_closes(one), None);
    let mut other = without_closes(other);
    if kind != Kind::Union && same_way {
        other = reversed(&other);
    }
    let other = with_previous(other, None);
    let (around_one, around_other) = (extent(&one).unwrap_or(NO_SIZE), extent(&other).unwrap_or(NO_SIZE));
    let drawn = |cut: Vec<Segment>| with_previous(cut, None).into_iter().filter(is_drawn).collect::<Vec<_>>();
    let cut_one = drawn(cut(&one, &other, around_other)?);
    let cut_other = drawn(cut(&other, &one, around_one)?);
    let picked = if kind == Kind::Exclude {
        [cut_one, cut_other].concat()
    } else {
        pick(
            kind,
            &Region::new(&one, around_one),
            cut_one,
            &Region::new(&other, around_other),
            cut_other,
        )
    };
    Ok(close_subpaths(&with_moves(&without_repeated(picked))))
}

/// `create-union`, `create-difference` and `create-intersection`.
///
/// A union looks also at what is inside of the lines that it picked, but those have no move and Penpot finds nothing inside
/// of them, so every line of the border that both have is added.
fn pick(kind: Kind, one: &Region, cut_one: Vec<Segment>, other: &Region, cut_other: Vec<Segment>) -> Vec<Segment> {
    let inside = kind == Kind::Intersection;
    let mut picked: Vec<Segment> = cut_one.iter().filter(|segment| other.has(segment) == inside).copied().collect();
    let in_one: Vec<(Segment, bool)> = cut_other.into_iter().map(|segment| (segment, one.has(&segment))).collect();
    let of_other = |wanted: &dyn Fn(&Segment, bool) -> bool| {
        in_one
            .iter()
            .filter(|(segment, inside)| wanted(segment, *inside))
            .map(|(segment, _)| *segment)
            .collect::<Vec<_>>()
    };
    match kind {
        Kind::Union => {
            picked.extend(of_other(&|_, inside| !inside));
            picked.extend(of_other(&|segment, inside| inside && is_over(segment, &cut_one)));
        }
        Kind::Difference => picked.extend(of_other(&|segment, inside| inside && !is_over(segment, &cut_one))),
        _ => picked.extend(of_other(&|_, inside| inside)),
    }
    picked
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::path::Command;
    use crate::value::Point;

    fn square(from: f64, to: f64) -> Vec<Segment> {
        let corners = [(from, from), (to, from), (to, to), (from, to), (from, from)].map(|(x, y)| Point::new(x, y));
        let lines = corners[1..].iter().map(|corner| Segment::line(*corner));
        std::iter::once(Segment::start(corners[0])).chain(lines).collect()
    }

    fn joined(kind: Kind) -> (usize, Vec<(f64, f64)>) {
        let content = join(kind, &square(0.0, 10.0), &square(5.0, 15.0)).unwrap();
        let starts = content.iter().filter(|segment| segment.command == Command::Move).count();
        (starts, content.iter().map(|segment| (segment.to.x, segment.to.y)).collect())
    }

    #[test]
    fn two_squares() {
        let (starts, union) = joined(Kind::Union);
        assert_eq!((starts, union.len()), (1, 9));
        let (starts, common) = joined(Kind::Intersection);
        assert_eq!((starts, common.len()), (1, 5));
        assert!(common.iter().all(|(x, y)| (5.0..=10.0).contains(x) && (5.0..=10.0).contains(y)));
        assert!(!joined(Kind::Difference).1.contains(&(10.0, 10.0)));
        assert_eq!(joined(Kind::Exclude).1.iter().filter(|corner| **corner == (15.0, 15.0)).count(), 1);
    }

    #[test]
    fn nothing_and_something() {
        assert_eq!(join(Kind::Union, &[], &square(0.0, 1.0)).unwrap().len(), 5);
        assert!(join(Kind::Intersection, &[], &square(0.0, 1.0)).unwrap().is_empty());
    }
}
