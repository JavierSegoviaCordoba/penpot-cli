// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The lines of a path as a list of maps, which is how files had them before the bytes: `{:command :line-to :params {:x 1 :y 2}}`.

use crate::cljs::Keyword;
use crate::refused::{Refused, Result};
use crate::value::Value;

/// The place of each command is its number in the bytes, from 1.
const COMMANDS: [&str; 4] = ["move-to", "line-to", "curve-to", "close-path"];
/// In the order of the bytes.
const PARAMS: [&str; 6] = ["c1x", "c1y", "c2x", "c2y", "x", "y"];

/// The number of a command and its params, the ones that it has.
pub type Written = (u16, [Option<f64>; 6]);

fn command(segment: &Value) -> Result<u16> {
    let command = segment.get(Keyword::new("command")).as_keyword();
    let place = command.and_then(|command| (1..).zip(COMMANDS).find(|(_, known)| command.name() == *known));
    place
        .map(|(place, _)| place)
        .ok_or_else(|| Refused::new("a path has a line that Penpot does not know"))
}

fn params(segment: &Value) -> Result<[Option<f64>; 6]> {
    let given = segment.get(Keyword::new("params"));
    let Some(map) = given.as_map() else {
        return if given.is_nil() {
            Ok([None; 6])
        } else {
            Err(Refused::new("a path has a line without its points"))
        };
    };
    let mut found = [None; 6];
    for (key, value) in map.iter() {
        let place = key.as_keyword().and_then(|key| PARAMS.iter().position(|known| key.name() == *known));
        let (Some(place), Value::Number(number)) = (place, value) else {
            return Err(Refused::new("a path has a point that is not two numbers"));
        };
        found[place] = Some(*number);
    }
    Ok(found)
}

pub fn read(segments: &[Value]) -> Result<Vec<Written>> {
    segments.iter().map(|segment| Ok((command(segment)?, params(segment)?))).collect()
}

/// `from-plain`: the numbers that are in the bytes of each line.
pub fn numbers((command, params): &Written) -> [f64; 6] {
    let [c1x, c1y, c2x, c2y, x, y] = *params;
    let (x, y) = (x.unwrap_or(0.0), y.unwrap_or(0.0));
    match command {
        1 | 2 => [0.0, 0.0, 0.0, 0.0, x, y],
        3 => [c1x.unwrap_or(x), c1y.unwrap_or(y), c2x.unwrap_or(x), c2y.unwrap_or(y), x, y],
        _ => [0.0; 6],
    }
}

/// The list that Penpot sees when it reads the bytes one by one.
pub fn write(segments: &[Written]) -> Vec<Value> {
    let params = |params: &[Option<f64>; 6]| {
        // the point goes first, and then the handles
        let order = [4, 5, 0, 1, 2, 3].into_iter();
        Value::map(order.filter_map(|at| Some((Keyword::new(PARAMS[at]), params[at]?.into()))))
    };
    let segment = |(command, given): &Written| {
        Value::map([
            (Keyword::new("command"), Value::Keyword(Keyword::new(COMMANDS[usize::from(*command) - 1]))),
            (Keyword::new("params"), params(given)),
        ])
    };
    segments.iter().map(segment).collect()
}
