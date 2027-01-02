// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Straight lines and curves from any letter of some path data: `absolutizePathData` and `simplifyPathData` of parser.js.

use anyhow::{Result, bail};
use penpot_sync_engine::path::{Command as Kind, Segment};
use penpot_sync_engine::value::Point;

use super::arc::{Arc, curves};
use super::commands::Command;

const CORNER: Point = Point::new(0.0, 0.0);

struct Pen {
    at: Point,
    start: Point,
    /// The last handle, and whether the line before this one left it there for this one.
    handle: Point,
    last: u8,
    lines: Vec<Segment>,
}

pub fn simplified(commands: &[Command]) -> Result<Vec<Segment>> {
    let mut pen = Pen {
        at: CORNER,
        start: CORNER,
        handle: CORNER,
        last: 0,
        lines: Vec::new(),
    };
    for command in commands {
        pen.follow(command)?;
        pen.last = command.letter.to_ascii_uppercase();
    }
    Ok(pen.lines)
}

impl Pen {
    /// The handle on the other side of the last one, when the line before is of the same kind.
    fn mirrored(&self, kinds: [u8; 2]) -> Point {
        if kinds.contains(&self.last) {
            Point::new(self.at.x + (self.at.x - self.handle.x), self.at.y + (self.at.y - self.handle.y))
        } else {
            self.at
        }
    }

    fn line(&mut self, to: Point) {
        self.lines.push(Segment::line(to));
        self.at = to;
    }

    fn curve(&mut self, one: Point, two: Point, to: Point) {
        self.lines.push(Segment::curve(to, one, two));
        self.handle = two;
        self.at = to;
    }

    /// A curve with one handle, with the two that do the same.
    fn bent(&mut self, handle: Point, to: Point) {
        let near = |from: Point| Point::new(from.x + (2.0 * (handle.x - from.x)) / 3.0, from.y + (2.0 * (handle.y - from.y)) / 3.0);
        self.curve(near(self.at), near(to), to);
        self.handle = handle;
    }

    fn follow(&mut self, command: &Command) -> Result<()> {
        let numbers = &command.numbers;
        let from = if command.letter.is_ascii_lowercase() { self.at } else { CORNER };
        let is_near = command.letter.is_ascii_lowercase();
        let add = |from: f64, number: f64| if is_near { from + number } else { number };
        let point = |at: usize| Point::new(add(from.x, numbers[at]), add(from.y, numbers[at + 1]));
        match command.letter.to_ascii_uppercase() {
            b'M' => {
                self.at = point(0);
                self.start = self.at;
                self.lines.push(Segment::start(self.at));
            }
            b'L' => self.line(point(0)),
            b'H' => self.line(Point::new(add(from.x, numbers[0]), self.at.y)),
            b'V' => self.line(Point::new(self.at.x, add(from.y, numbers[0]))),
            b'C' => self.curve(point(0), point(2), point(4)),
            b'S' => self.curve(self.mirrored(*b"CS"), point(0), point(2)),
            b'Q' => self.bent(point(0), point(2)),
            b'T' => self.bent(self.mirrored(*b"QT"), point(0)),
            b'A' => {
                let arc = Arc {
                    from: self.at,
                    to: point(5),
                    radii: Point::new(numbers[0].abs(), numbers[1].abs()),
                    turn: numbers[2],
                    is_large: numbers[3] == 1.0,
                    is_forward: numbers[4] == 1.0,
                };
                if arc.radii.x == 0.0 || arc.radii.y == 0.0 {
                    bail!("an arc of d has no radius, and Penpot does not read it");
                }
                if arc.from != arc.to {
                    self.lines.extend(curves(&arc));
                    self.at = arc.to;
                }
            }
            _ => {
                self.lines.push(Segment {
                    command: Kind::Close,
                    ..Segment::start(CORNER)
                });
                self.at = self.start;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::lines;
    use super::*;

    #[test]
    fn letters_in_small_count_from_the_last_point() {
        let all = lines("M10 10h5v5zl1 1").unwrap();
        let ends: Vec<Point> = all.iter().map(|line| line.to).collect();
        let expected = [(10.0, 10.0), (15.0, 10.0), (15.0, 15.0), (0.0, 0.0), (11.0, 11.0)];
        assert_eq!(ends, expected.map(|(x, y)| Point::new(x, y)));
    }

    #[test]
    fn a_curve_without_its_first_handle_goes_on_as_the_last_one() {
        let all = lines("M0 0C0 1 2 3 4 4S7 8 8 8").unwrap();
        assert_eq!(all[2].handles, [Point::new(6.0, 5.0), Point::new(7.0, 8.0)]);
        let bent = lines("M0 0Q3 0 6 6t6 6").unwrap();
        assert_eq!(bent[1].handles, [Point::new(2.0, 0.0), Point::new(4.0, 2.0)]);
        assert_eq!(bent[2].handles[0], Point::new(8.0, 10.0));
    }
}
