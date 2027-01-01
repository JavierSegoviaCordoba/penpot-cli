// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `content->selrect`: the rectangle around the lines of a path.

use super::{Command, Segment};
use crate::refused::{Refused, Result};
use crate::value::{Point, Rect};

pub fn extent(content: &[Segment]) -> Result<Rect> {
    let mut reached = extremities(content);
    if reached.is_empty() {
        reached = content
            .iter()
            .filter(|segment| segment.command != Command::Close)
            .map(|segment| segment.to)
            .collect();
    }
    if reached.is_empty() {
        return Ok(Rect::make(0.0, 0.0, 0.01, 0.01));
    }
    Rect::of_points(reached).ok_or_else(|| Refused::new("a path has a size that is not a number"))
}

/// `calculate-extremities`. At each step it forgets one move at the end.
fn extremities(content: &[Segment]) -> Vec<Point> {
    let mut points = Vec::new();
    let (mut from, mut start) = (None, None);
    let mut left = content;
    while let Some(last) = left.last() {
        if last.command == Command::Move {
            left = &left[..left.len() - 1];
        }
        let Some((segment, rest)) = left.split_first() else { break };
        left = rest;
        match segment.command {
            Command::Move => {
                points.push(segment.to);
                (from, start) = (Some(segment.to), Some(segment.to));
            }
            Command::Close => {
                points.extend(start);
                from = start;
            }
            Command::Line | Command::Curve => {
                if let Some(from) = from {
                    points.extend([from, segment.to]);
                    if segment.command == Command::Curve {
                        points.extend(Segment { from, ..*segment }.as_curve().turns());
                    }
                }
                from = Some(segment.to);
            }
        }
    }
    points
}
