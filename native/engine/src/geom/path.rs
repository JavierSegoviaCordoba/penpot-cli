// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The lines of a path, on the bytes of `app.common.types.path.impl`: 28 for each segment, with its numbers as float32.

use super::plain_path::{self, Written};
use crate::refused::{Refused, Result};
use crate::value::{Matrix, Point, Value};

const SEGMENT: usize = 28;
const MOVE: u16 = 1;
const LINE: u16 = 2;
const CURVE: u16 = 3;
const CLOSE: u16 = 4;
const LEAST: f64 = -2_147_483_648.0;
const MOST: f64 = 2_147_483_647.0;

/// Where each command has its points.
fn places(command: u16) -> &'static [usize] {
    match command {
        MOVE | LINE => &[20],
        CURVE => &[4, 12, 20],
        _ => &[],
    }
}

fn command(segment: &[u8; SEGMENT]) -> u16 {
    u16::from_le_bytes([segment[0], segment[1]])
}

fn number(segment: &[u8; SEGMENT], at: usize) -> f64 {
    f64::from(f32::from_le_bytes([segment[at], segment[at + 1], segment[at + 2], segment[at + 3]]))
}

fn bytes(content: &Value) -> Result<&[u8]> {
    match content {
        Value::Path(bytes) => Ok(bytes),
        _ => Err(Refused::new("a path is not written as path data")),
    }
}

/// `path-data`: the bytes of the lines that are written as a list. A nil has none.
pub fn path_data(content: &Value) -> Result<Value> {
    Ok(match content {
        Value::Path(_) => content.clone(),
        Value::Nil => Value::Path(Vec::new().into()),
        Value::Vector(items) | Value::List(items) => {
            let segments = plain_path::read(items)?;
            let bytes = segments.iter().flat_map(|segment| path_segment(segment.0, plain_path::numbers(segment)));
            Value::Path(bytes.collect::<Vec<u8>>().into())
        }
        _ => return Err(Refused::new("a path is not written as path data")),
    })
}

/// The lines as Penpot reads them one by one, in any of its two forms: the number of the command, the two handles and the point.
pub fn path_as_written(content: &Value) -> Result<Vec<Written>> {
    if let Value::Vector(items) | Value::List(items) = content {
        return plain_path::read(items);
    }
    let written = |segment: &[u8; SEGMENT]| {
        let mut params = [None; 6];
        for at in places(command(segment)).iter().flat_map(|at| [*at, at + 4]) {
            params[at / 4 - 1] = Some(clamped(segment, at));
        }
        (command(segment), params)
    };
    Ok(read(content)?.into_iter().map(written).collect())
}

/// `transform-content`.
pub fn transform_content(content: &Value, matrix: &Matrix) -> Result<Value> {
    let content = path_data(content)?;
    let mut moved = bytes(&content)?.to_vec();
    for segment in moved.as_chunks_mut::<SEGMENT>().0 {
        for at in places(command(segment)) {
            let to = Point::new(number(segment, *at), number(segment, at + 4)).transform(matrix);
            segment[*at..at + 4].copy_from_slice(&(to.x as f32).to_le_bytes());
            segment[at + 4..at + 8].copy_from_slice(&(to.y as f32).to_le_bytes());
        }
    }
    Ok(Value::Path(moved.into()))
}

/// `move-content`.
pub fn move_content(content: &Value, by: Point) -> Result<Value> {
    if by == Point::new(0.0, 0.0) {
        return Ok(content.clone());
    }
    transform_content(content, &Matrix::translation(by))
}

/// `content-close?`: the same segments with their numbers almost equal.
pub fn content_close(one: &Value, other: &Value) -> Result<bool> {
    let (one, other) = (path_as_written(one)?, path_as_written(other)?);
    let close = |(a, b): (Option<f64>, Option<f64>)| match (a, b) {
        (Some(a), Some(b)) => super::number::close(a, b),
        (a, b) => a.is_none() && b.is_none(),
    };
    let same = |((a, one), (b, other)): (Written, Written)| a == b && one.into_iter().zip(other).all(close);
    Ok(one.len() == other.len() && one.into_iter().zip(other).all(same))
}

/// The segments that Penpot knows. The others are not in the list that it makes of a path.
fn read(content: &Value) -> Result<Vec<&[u8; SEGMENT]>> {
    if content.is_nil() {
        return Ok(Vec::new());
    }
    let segments = bytes(content)?.as_chunks::<SEGMENT>().0;
    Ok(segments.iter().filter(|segment| (MOVE..=CLOSE).contains(&command(segment))).collect())
}

/// The segments with their commands and their numbers: the two handles and the point, as `-lookup` gives them.
pub fn path_numbers(content: &Value) -> Result<Vec<(u16, [f64; 6])>> {
    let numbers = |segment: &[u8; SEGMENT]| [4, 8, 12, 16, 20, 24].map(|at| clamped(segment, at));
    Ok(read(content)?.into_iter().map(|segment| (command(segment), numbers(segment))).collect())
}

/// One segment as `from-plain` writes it.
pub fn path_segment(command: u16, numbers: [f64; 6]) -> [u8; SEGMENT] {
    let mut segment = [0; SEGMENT];
    segment[..2].copy_from_slice(&command.to_le_bytes());
    for (place, number) in segment[4..].as_chunks_mut::<4>().0.iter_mut().zip(numbers) {
        *place = (number.clamp(LEAST, MOST) as f32).to_le_bytes();
    }
    segment
}

/// `normalize-coord`.
fn clamped(segment: &[u8; SEGMENT], at: usize) -> f64 {
    number(segment, at).clamp(LEAST, MOST)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(segments: &[(u16, [f32; 6])]) -> Value {
        let mut bytes = Vec::new();
        for (command, numbers) in segments {
            bytes.extend(command.to_le_bytes());
            bytes.extend([0, 0]);
            numbers.iter().for_each(|number| bytes.extend(number.to_le_bytes()));
        }
        Value::Path(bytes.into())
    }

    #[test]
    fn only_the_points_of_each_command_move() {
        let unused = [9.0, 9.0, 9.0, 9.0];
        let with = |x, y| [unused[0], unused[1], unused[2], unused[3], x, y];
        let before = path(&[(MOVE, with(1.0, 2.0)), (CURVE, [1.0, 1.0, 2.0, 2.0, 3.0, 3.0]), (CLOSE, with(0.0, 0.0))]);
        let after = path(&[
            (MOVE, with(11.0, 1.0)),
            (CURVE, [11.0, 0.0, 12.0, 1.0, 13.0, 2.0]),
            (CLOSE, with(0.0, 0.0)),
        ]);
        assert_eq!(move_content(&before, Point::new(10.0, -1.0)).unwrap(), after);
        assert!(content_close(&before, &before).unwrap());
        assert!(!content_close(&before, &after).unwrap());
        assert_eq!(move_content(&Value::Nil, Point::new(1.0, 1.0)).unwrap(), path(&[]));
    }
}
