// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The box of a path. From `app.common.types.path.segment`.

use penpot_sync_engine::geom::{Written, path_as_written};
use penpot_sync_engine::refused::{Refused, Result};
use penpot_sync_engine::value::{Point, Rect, Value};

use super::curve;

#[derive(Clone, Copy)]
enum Segment {
    Move(Point),
    Line(Point),
    Curve { first: Point, second: Point, to: Point },
    Close,
}

impl Segment {
    fn read((command, [c1x, c1y, c2x, c2y, x, y]): Written) -> Result<Self> {
        let point = |x: Option<f64>, y: Option<f64>| {
            let (Some(x), Some(y)) = (x, y) else {
                return Err(Refused::new("a path has a line without its points"));
            };
            Ok(Point::new(x, y))
        };
        Ok(match command {
            1 => Self::Move(point(x, y)?),
            2 => Self::Line(point(x, y)?),
            3 => Self::Curve {
                first: point(c1x, c1y)?,
                second: point(c2x, c2y)?,
                to: point(x, y)?,
            },
            _ => Self::Close,
        })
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
    let segments = path_as_written(content)?.into_iter().map(Segment::read).collect::<Result<Vec<_>>>()?;
    let mut found = extremities(&segments)?;
    if found.is_empty() {
        found = segments.into_iter().filter_map(Segment::end).collect();
    }
    Ok(Rect::of_points(found).unwrap_or_else(|| Rect::make(0.0, 0.0, 0.01, 0.01)))
}

#[cfg(test)]
mod tests {
    use penpot_sync_engine::geom::write_plain_path;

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
    fn a_list_of_lines_has_the_box_of_its_bytes() {
        let arch = path(&[(1, [0.0; 6]), (3, [0.0, 8.0, 10.0, 8.0, 10.0, 0.0]), (4, [0.0; 6])]);
        let plain = write_plain_path(&path_as_written(&arch).unwrap());
        assert_eq!(selrect_of(&Value::vector(plain)).unwrap(), selrect_of(&arch).unwrap());
    }

    #[test]
    fn a_move_that_paints_nothing_is_not_seen() {
        let line = [(1, [0.0; 6]), (2, [0.0, 0.0, 0.0, 0.0, 4.0, 4.0]), (1, [0.0, 0.0, 0.0, 0.0, 90.0, 90.0])];
        assert_eq!(selrect_of(&path(&line)).unwrap().width, 4.0);
        assert!(selrect_of(&path(&[(4, [0.0; 6])])).is_err());
    }
}
