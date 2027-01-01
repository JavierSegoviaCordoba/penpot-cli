// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `app.common.types.path.subpath`: the pieces of a path, and how they are joined.

use crate::path::{Command, Segment};
use crate::value::Point;

pub struct Subpath {
    from: Point,
    to: Point,
    pub data: Vec<Segment>,
}

/// `pt=`.
fn near(a: Point, b: Point) -> bool {
    a.distance(b) < 0.1
}

impl Subpath {
    /// `is-closed?`.
    fn is_closed(&self) -> bool {
        near(self.from, self.to)
    }

    /// `add-subpath-command`.
    fn add(&mut self, segment: Segment) {
        let segment = match segment.command {
            Command::Close if self.is_closed() => return,
            Command::Close => Segment::line(self.from),
            _ => segment,
        };
        self.to = segment.to;
        self.data.push(segment);
    }

    /// `reverse-subpath`. Each line keeps the `from` that it had.
    fn reversed(&self) -> Self {
        let mut data = vec![Segment::start(self.to)];
        data.extend(self.data.windows(2).rev().map(|pair| Segment {
            to: pair[0].to,
            handles: [pair[1].handles[1], pair[1].handles[0]],
            ..pair[1]
        }));
        Self {
            from: self.to,
            to: self.from,
            data,
        }
    }

    /// `subpaths-join`.
    fn join(&mut self, other: &Self) {
        self.data.extend_from_slice(&other.data[1..]);
        self.to = other.to;
    }
}

/// `get-subpaths`.
pub fn subpaths(content: &[Segment]) -> Vec<Subpath> {
    let mut all: Vec<Subpath> = Vec::new();
    for segment in content {
        if segment.command == Command::Move {
            all.push(Subpath {
                from: segment.to,
                to: segment.to,
                data: vec![*segment],
            });
        } else if let Some(last) = all.last_mut() {
            last.add(*segment);
        }
    }
    all
}

fn joined(subpaths: impl IntoIterator<Item = Subpath>) -> Vec<Segment> {
    subpaths.into_iter().flat_map(|subpath| subpath.data).collect()
}

/// `reverse-content`.
pub fn reversed(content: &[Segment]) -> Vec<Segment> {
    joined(subpaths(content).iter().map(Subpath::reversed).rev())
}

/// `close-subpaths`: joins the pieces that touch, until no other one touches.
pub fn close_subpaths(content: &[Segment]) -> Vec<Segment> {
    let mut left = subpaths(content);
    let mut done = Vec::new();
    while !left.is_empty() {
        let mut current = left.remove(0);
        while !current.is_closed() && merge(&mut current, &mut left) {}
        done.push(current);
    }
    joined(done)
}

/// `merge-paths`: joins to one piece the others that touch it, and says if there was any.
fn merge(candidate: &mut Subpath, others: &mut Vec<Subpath>) -> bool {
    let before = others.len();
    others.retain_mut(|other| {
        if other.is_closed() {
            return true;
        }
        if near(candidate.to, other.from) {
            candidate.join(other);
        } else if near(candidate.from, other.to) {
            other.join(candidate);
            std::mem::swap(candidate, other);
        } else if near(candidate.to, other.to) {
            candidate.join(&other.reversed());
        } else if near(candidate.from, other.from) {
            let mut first = other.reversed();
            first.join(candidate);
            *candidate = first;
        } else {
            return true;
        }
        false
    });
    others.len() < before
}

/// `clockwise?`, by the area of the first piece.
pub fn is_clockwise(content: &[Segment]) -> bool {
    let all = subpaths(content);
    let Some(first) = all.first() else { return false };
    let next = first.data.iter().skip(1).chain(first.data.first());
    let parts = first.data.iter().zip(next);
    let area = parts.fold(0.0, |area, (one, two)| area + (one.to.x * two.to.y - two.to.x * one.to.y));
    area > 0.0
}
