// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The functions of the library that are given things: `functions` of the parser, and the ones of `unaryOps` that look at more than a number.

use std::rc::Rc;

use super::Stop;
use super::functions::{hypot, limit, power, round_to, unary};
use super::gamma::{factorial, gamma};
use super::thing::{Thing, joined};

const FUNCTIONS: [&str; 17] = [
    "random", "fac", "min", "max", "hypot", "pyt", "pow", "atan2", "if", "gamma", "roundTo", "map", "fold", "filter", "indexOf", "join", "sum",
];

type Answer<'a> = Result<Thing<'a>, Stop>;
/// Calls a function that was given to another one.
type Calls<'a, 'c> = dyn FnMut(&Thing<'a>, &[Thing<'a>]) -> Answer<'a> + 'c;

/// The one name of a function that the library has with several.
fn one_name(name: &'static str) -> &'static str {
    match name {
        "ln" => "log",
        "lg" => "log10",
        "pyt" => "hypot",
        "fac" => "!",
        name => name,
    }
}

pub fn find<'a>(name: &str) -> Option<Thing<'a>> {
    let name = FUNCTIONS.iter().chain(&super::stream::UNARY).find(|known| **known == name)?;
    Some(Thing::Function(one_name(name)))
}

/// If the name alone may be called, and not only used before something.
pub fn is_registered(name: &str) -> bool {
    name == "!" || FUNCTIONS.contains(&name)
}

/// The ones of `Math`, which may also be called when they come from a list.
pub fn is_maths(name: &str) -> bool {
    !matches!(name, "-" | "+" | "not" | "length") && super::stream::UNARY.contains(&name)
}

fn length(thing: &Thing) -> Result<usize, Stop> {
    Ok(match thing {
        Thing::List(items) => items.len(),
        other => other.to_text()?.encode_utf16().count(),
    })
}

#[expect(clippy::cast_precision_loss)]
pub fn count<'a>(n: usize) -> Thing<'a> {
    Thing::Number(n as f64)
}

fn index_of<'a>(wanted: &Thing<'a>, place: &Thing<'a>) -> Answer<'a> {
    let at = match place {
        Thing::List(items) => items.iter().position(|item| item == wanted),
        Thing::Text(text) => text.find(&wanted.to_text()?).map(|at| text[..at].encode_utf16().count()),
        _ => return Err(Stop::Thrown),
    };
    Ok(at.map_or(Thing::Number(-1.0), count))
}

/// More than half a million quarters of a turn, from where V8 takes them away in another way.
fn is_huge(angle: f64) -> bool {
    angle.is_finite() && angle.abs() > 823_549.0
}

/// `map`, `filter` and `fold`: a function for each thing of a list.
fn each<'a>(name: &str, given: &[Thing<'a>], calls: &mut Calls<'a, '_>) -> Answer<'a> {
    let (f, start, items) = match given {
        [f, start, Thing::List(items), ..] if name == "fold" => (f, start, items),
        [f, Thing::List(items), ..] if name != "fold" => (f, &Thing::Undefined, items),
        _ => return Err(Stop::Thrown),
    };
    if !f.is_function() {
        return Err(Stop::Thrown);
    }
    let (mut all, mut last) = (Vec::new(), start.clone());
    for (i, item) in items.iter().enumerate() {
        match name {
            "fold" => last = calls(f, &[last, item.clone(), count(i)])?,
            "map" => all.push(calls(f, &[item.clone(), count(i)])?),
            _ if calls(f, &[item.clone(), count(i)])?.truthy() => all.push(item.clone()),
            _ => {}
        }
    }
    Ok(if name == "fold" { last } else { Thing::List(Rc::new(all)) })
}

pub fn call<'a>(name: &str, given: &[Thing<'a>], calls: &mut Calls<'a, '_>) -> Answer<'a> {
    let get = |at: usize| given.get(at).cloned().unwrap_or(Thing::Undefined);
    let (first, second) = (get(0), get(1));
    Ok(Thing::Number(match name {
        "random" => return Err(Stop::Unported("a random number")),
        "if" => return Ok(if first.truthy() { second } else { get(2) }),
        "not" => return Ok(Thing::Bool(!first.truthy())),
        "map" | "filter" | "fold" => return each(name, given, calls),
        "indexOf" => return index_of(&first, &second),
        "join" => match (&second, &first) {
            (Thing::List(items), Thing::Undefined) => return Ok(Thing::text(&joined(items, ",")?)),
            (Thing::List(items), between) => return Ok(Thing::text(&joined(items, &between.to_text()?)?)),
            _ => return Err(Stop::Thrown),
        },
        "sum" => match &first {
            Thing::List(items) => items.iter().fold(0.0, |sum, item| sum + item.number()),
            _ => return Err(Stop::Thrown),
        },
        "length" => return Ok(count(length(&first)?)),
        "min" | "max" => match given {
            [Thing::List(items)] => limit(items.iter().map(Thing::number), name == "max"),
            _ => limit(given.iter().map(Thing::number), name == "max"),
        },
        "hypot" => hypot(&given.iter().map(Thing::number).collect::<Vec<_>>()),
        "pow" => power(first.number(), second.number()),
        "atan2" => libm::atan2(first.number(), second.number()),
        "!" => factorial(&first)?,
        "gamma" => gamma(&first),
        "roundTo" if matches!(second, Thing::Undefined) => unary("round", first.number()),
        "roundTo" => round_to(first.number(), second.number()),
        "sin" | "cos" if is_huge(first.number()) => return Err(Stop::Unported("the sine of a huge number")),
        name => unary(name, first.number()),
    }))
}
