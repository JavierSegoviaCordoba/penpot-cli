// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The box of a path. From `app.common.types.path.segment`.

use penpot_sync_engine::refused::{Refused, Result};
use penpot_sync_engine::value::{Point, Rect, Value};

use super::curve;

/// The bytes of a segment in `app.common.types.path.impl`.
const SEGMENT: usize = 28;

#[derive(Clone, Copy)]
enum Segment {
    Move(Point),
    Line(Point),
    Curve { first: Point, second: Point, to: Point },
    Close,
}

fn point(segment: &[u8; SEGMENT], at: usize) -> Point {
    let number = |at: usize| {
        let bytes = [segment[at], segment[at + 1], segment[at + 2], segment[at + 3]];
        f64::from(f32::from_le_bytes(bytes)).clamp(-2_147_483_648.0, 2_147_483_647.0)
    };
    Point::new(number(at), number(at + 4))
}

impl Segment {
    /// Nil when it is not one that Penpot knows: it is not in the list that it makes of a path.
    fn read(segment: &[u8; SEGMENT]) -> Option<Self> {
        match u16::from_le_bytes([segment[0], segment[1]]) {
            1 => Some(Self::Move(point(segment, 20))),
            2 => Some(Self::Line(point(segment, 20))),
            3 => Some(Self::Curve {
                first: point(segment, 4),
                second: point(segment, 12),
                to: point(segment, 20),
            }),
            4 => Some(Self::Close),
            _ => None,
        }
    }

    fn end(self) -> Option<Point> {
        match self {
            Self::Move(to) | Self::Line(to) | Self::Curve { to, .. } => Some(to),
            Self::Close => None,
        }
    }
}

/// `calculate-extremities`.
fn extremities(content: &[Segment]) -> Result<Vec<Point>> {
    let mut found = Vec::new();
    let (mut rest, mut from, mut began) = (content, None, None);
    while let Some(last) = rest.last() {
        // One that moves and paints nothing after it: one of them goes away each time.
        if matches!(last, Segment::Move(_)) {
            rest = &rest[..rest.len() - 1];
        }
        let Some((segment, others)) = rest.split_first() else { break };
        rest = others;
        match *segment {
            Segment::Move(to) => {
                found.push(to);
                began = Some(to);
                from = began;
            }
            Segment::Close => {
                found.push(began.ok_or_else(|| Refused::new("a path is closed before it begins"))?);
                from = began;
            }
            Segment::Line(to) => {
                found.extend(from.into_iter().flat_map(|from| [from, to]));
                from = Some(to);
            }
            Segment::Curve { first, second, to } => {
                if let Some(from) = from {
                    found.extend([from, to]);
                    found.extend(curve::extremities(from, to, first, second));
                }
                from = Some(to);
            }
        }
    }
    Ok(found)
}

/// `content->selrect`.
pub fn selrect_of(content: &Value) -> Result<Rect> {
    let Value::Path(bytes) = content else {
        return Err(Refused::new("a path is not written as path data"));
    };
    let segments: Vec<_> = bytes.as_chunks::<SEGMENT>().0.iter().filter_map(Segment::read).collect();
    let mut found = extremities(&segments)?;
    if found.is_empty() {
        found = segments.into_iter().filter_map(Segment::end).collect();
    }
    Ok(Rect::of_points(found).unwrap_or_else(|| Rect::make(0.0, 0.0, 0.01, 0.01)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(segments: &[(u16, [f32; 6])]) -> Value {
        let bytes = segments.iter().flat_map(|(command, numbers)| {
            let numbers = numbers.iter().flat_map(|number| number.to_le_bytes());
            command.to_le_bytes().into_iter().chain([0, 0]).chain(numbers).collect::<Vec<_>>()
        });
        Value::Path(bytes.collect::<Vec<_>>().into())
    }

    #[test]
    fn a_curve_goes_out_of_its_ends() {
        let arch = path(&[(1, [0.0; 6]), (3, [0.0, 8.0, 10.0, 8.0, 10.0, 0.0])]);
        let rect = selrect_of(&arch).unwrap();
        assert_eq!((rect.x, rect.y, rect.width, rect.height), (0.0, 0.0, 10.0, 6.0));
    }

    #[test]
    fn a_move_that_paints_nothing_is_not_seen() {
        let line = [(1, [0.0; 6]), (2, [0.0, 0.0, 0.0, 0.0, 4.0, 4.0]), (1, [0.0, 0.0, 0.0, 0.0, 90.0, 90.0])];
        assert_eq!(selrect_of(&path(&line)).unwrap().width, 4.0);
        assert!(selrect_of(&path(&[(4, [0.0; 6])])).is_err());
    }
}
