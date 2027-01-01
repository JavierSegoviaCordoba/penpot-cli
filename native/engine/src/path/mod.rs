// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The lines of a path one by one, as `app.common.types.path` has them when it works with them.

mod curve;
mod extent;
mod line;
mod measure;
mod roots;

pub use curve::{Curve, between};
pub use extent::extent;
pub use line::{Line, in_reach, place_in_line, same};
pub use measure::{flipped, measure};

use crate::geom::{path_numbers, path_segment};
use crate::refused::{Refused, Result};
use crate::value::{Point, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Move = 1,
    Line = 2,
    Curve = 3,
    Close = 4,
}

/// `from` is the `:prev` of Penpot: it has a meaning only in a list that went through `with_previous`, and it is not put right when a line is turned around, as there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Segment {
    pub command: Command,
    pub from: Point,
    pub to: Point,
    pub handles: [Point; 2],
}

const NOWHERE: Point = Point::new(0.0, 0.0);

impl Segment {
    const fn plain(command: Command, to: Point) -> Self {
        Self {
            command,
            from: NOWHERE,
            to,
            handles: [NOWHERE; 2],
        }
    }

    /// `make-move-to`.
    pub const fn start(to: Point) -> Self {
        Self::plain(Command::Move, to)
    }

    /// `make-line-to`.
    pub const fn line(to: Point) -> Self {
        Self::plain(Command::Line, to)
    }

    /// `make-curve-to`.
    pub const fn curve(to: Point, one: Point, two: Point) -> Self {
        Self {
            handles: [one, two],
            ..Self::plain(Command::Curve, to)
        }
    }

    /// `command->line`.
    pub fn as_line(&self) -> Line {
        Line {
            from: self.from,
            to: self.to,
        }
    }

    /// `command->bezier`.
    pub fn as_curve(&self) -> Curve {
        Curve {
            from: self.from,
            to: self.to,
            one: self.handles[0],
            two: self.handles[1],
        }
    }
}

/// The lines of some path data. A nil has none.
pub fn read(content: &Value) -> Result<Vec<Segment>> {
    let segments = path_numbers(content)?.into_iter().map(|(command, [c1x, c1y, c2x, c2y, x, y])| {
        let to = Point::new(x, y);
        match command {
            1 => Segment::start(to),
            2 => Segment::line(to),
            3 => Segment::curve(to, Point::new(c1x, c1y), Point::new(c2x, c2y)),
            _ => Segment::plain(Command::Close, NOWHERE),
        }
    });
    let segments: Vec<Segment> = segments.collect();
    if segments.first().is_some_and(|first| first.command != Command::Move) {
        return Err(Refused::new("a path does not say where it starts"));
    }
    let places = segments.iter().flat_map(|segment| segment.handles.into_iter().chain([segment.to]));
    if places.into_iter().any(|place| !place.is_finite()) {
        return Err(Refused::new("a path has a place that is not a number"));
    }
    Ok(segments)
}

/// `path-data` and `from-plain`.
pub fn write(segments: &[Segment]) -> Value {
    let bytes = segments.iter().flat_map(|segment| {
        let [one, two] = segment.handles;
        path_segment(segment.command as u16, [one.x, one.y, two.x, two.y, segment.to.x, segment.to.y])
    });
    Value::Path(bytes.collect::<Vec<u8>>().into())
}

/// `add-previous`: each line knows where the one before it ended.
pub fn with_previous(mut segments: Vec<Segment>, first: Option<Point>) -> Vec<Segment> {
    let mut from = first;
    for segment in &mut segments {
        segment.from = from.unwrap_or(segment.from);
        from = Some(segment.to);
    }
    segments
}
