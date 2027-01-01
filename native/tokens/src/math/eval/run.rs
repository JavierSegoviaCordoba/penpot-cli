// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `evaluate`: does the steps of an expression.

use super::Stop;
use super::functions::{call, unary};
use super::parser::Step;
use super::stream::UNARY;

const FUNCTIONS: [&str; 17] = [
    "random", "fac", "min", "max", "hypot", "pyt", "pow", "atan2", "if", "gamma", "roundTo", "map", "fold", "filter", "indexOf", "join", "sum",
];

#[derive(Clone)]
enum Thing<'a> {
    Number(f64),
    Bool(bool),
    Function(&'a str),
    Later(&'a [Step]),
}

impl Thing<'_> {
    fn truthy(&self) -> bool {
        match self {
            Self::Number(n) => *n != 0.0 && !n.is_nan(),
            Self::Bool(b) => *b,
            Self::Function(_) | Self::Later(_) => true,
        }
    }

    fn number(&self) -> Result<f64, Stop> {
        match self {
            Self::Number(n) => Ok(*n),
            Self::Bool(b) => Ok(f64::from(u8::from(*b))),
            Self::Function(_) | Self::Later(_) => Err(Stop::Unported("maths with a function")),
        }
    }
}

fn compare<'a>(sign: &str, a: &Thing<'a>, b: &Thing<'a>) -> Result<Thing<'a>, Stop> {
    let same_kind = matches!((a, b), (Thing::Number(_), Thing::Number(_)) | (Thing::Bool(_), Thing::Bool(_)));
    let (a, b) = (a.number()?, b.number()?);
    Ok(Thing::Bool(match sign {
        "==" => same_kind && a == b,
        "!=" => !same_kind || a != b,
        ">" => a > b,
        "<" => a < b,
        ">=" => a >= b,
        _ => a <= b,
    }))
}

fn binary<'a>(sign: &str, a: &Thing<'a>, b: &Thing<'a>) -> Result<Thing<'a>, Stop> {
    Ok(Thing::Number(match sign {
        "+" => a.number()? + b.number()?,
        "-" => a.number()? - b.number()?,
        "*" => a.number()? * b.number()?,
        "/" => a.number()? / b.number()?,
        "%" => a.number()? % b.number()?,
        "^" => super::functions::power(a.number()?, b.number()?),
        "==" | "!=" | ">" | "<" | ">=" | "<=" => return compare(sign, a, b),
        "||" => return Err(Stop::Unported("texts that are joined")),
        _ => return Err(Stop::Unported("a search in a list")),
    }))
}

fn evaluate(steps: &[Step]) -> Result<Thing<'_>, Stop> {
    let mut stack: Vec<Thing> = Vec::new();
    for step in steps {
        let mut pop = || stack.pop().ok_or(Stop::Unported("an expression without all its parts"));
        let thing = match step {
            Step::Number(n) => Thing::Number(*n),
            Step::Bool(b) => Thing::Bool(*b),
            Step::Text => return Err(Stop::Unported("a text between quotes")),
            Step::Unported(what) => return Err(Stop::Unported(what)),
            Step::Name(name) if FUNCTIONS.contains(&name.as_str()) || UNARY.contains(&name.as_str()) => Thing::Function(name),
            Step::Name(_) => return Err(Stop::Thrown),
            Step::Later(steps) => Thing::Later(steps),
            Step::Unary(sign) => match (sign.as_str(), pop()?) {
                ("not", thing) => Thing::Bool(!thing.truthy()),
                ("length", _) => return Err(Stop::Unported("the length of something")),
                (sign, thing) => Thing::Number(unary(sign, thing.number()?)?),
            },
            Step::Binary(sign) if sign == "and" || sign == "or" => {
                let (Thing::Later(other), first) = (pop()?, pop()?) else {
                    return Err(Stop::Thrown);
                };
                Thing::Bool(if first.truthy() == (sign == "or") {
                    sign == "or"
                } else {
                    evaluate(other)?.truthy()
                })
            }
            Step::Binary(sign) => {
                let (b, a) = (pop()?, pop()?);
                binary(sign, &a, &b)?
            }
            Step::Choice => {
                let (Thing::Later(no), Thing::Later(yes), which) = (pop()?, pop()?, pop()?) else {
                    return Err(Stop::Thrown);
                };
                evaluate(if which.truthy() { yes } else { no })?
            }
            Step::Call(count) => {
                let mut given = (0..*count).map(|_| pop()).collect::<Result<Vec<_>, _>>()?;
                given.reverse();
                match pop()? {
                    Thing::Function("if") => match given.as_slice() {
                        [which, yes, no, ..] => if which.truthy() { yes } else { no }.clone(),
                        _ => return Err(Stop::Unported("an `if` without all its parts")),
                    },
                    Thing::Function(name) => {
                        let given = given.iter().map(Thing::number).collect::<Result<Vec<_>, _>>()?;
                        Thing::Number(call(name, &given)?)
                    }
                    _ => return Err(Stop::Thrown),
                }
            }
        };
        stack.push(thing);
    }
    match (stack.pop(), stack.is_empty()) {
        (Some(thing), true) => Ok(thing),
        _ => Err(Stop::Thrown),
    }
}

/// The number that is left at the end, if it is one.
pub fn run(steps: &[Step]) -> Result<Option<f64>, Stop> {
    Ok(match evaluate(steps)? {
        Thing::Number(0.0) => Some(0.0),
        Thing::Number(n) => Some(n),
        _ => None,
    })
}
