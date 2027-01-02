// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The signs between two things: `binaryOps`.

use std::cmp::Ordering;
use std::rc::Rc;

use super::Stop;
use super::functions::power;
use super::thing::Thing;

/// The order of two texts for JavaScript, which looks at the halves of the characters that are two.
fn order(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

fn compare(sign: &str, a: &Thing, b: &Thing) -> Result<bool, Stop> {
    let order = if a.compares_as_text() && b.compares_as_text() {
        Some(order(&a.to_text()?, &b.to_text()?))
    } else {
        a.number().partial_cmp(&b.number())
    };
    Ok(order.is_some_and(|order| match sign {
        ">" => order.is_gt(),
        "<" => order.is_lt(),
        ">=" => order.is_ge(),
        _ => order.is_le(),
    }))
}

/// The character in a place of a text.
fn character<'a>(text: &str, at: usize) -> Result<Thing<'a>, Stop> {
    let Some(unit) = text.encode_utf16().nth(at) else {
        return Ok(Thing::Undefined);
    };
    let found = char::from_u32(u32::from(unit)).ok_or(Stop::Unported("half of a character"))?;
    Ok(Thing::text(found.encode_utf8(&mut [0; 4])))
}

/// `thing[index | 0]`
fn part<'a>(thing: &Thing<'a>, index: &Thing<'a>) -> Result<Thing<'a>, Stop> {
    let index = penpot_sync_engine::cljs::js::to_int32(index.number());
    let Ok(at) = usize::try_from(index) else {
        return if matches!(thing, Thing::Undefined) {
            Err(Stop::Thrown)
        } else {
            Ok(Thing::Undefined)
        };
    };
    match thing {
        Thing::Undefined => Err(Stop::Thrown),
        Thing::List(items) => Ok(items.get(at).cloned().unwrap_or(Thing::Undefined)),
        Thing::Text(text) => character(text, at),
        _ => Ok(Thing::Undefined),
    }
}

/// `in`: what is looked for, and where.
fn is_in(wanted: &Thing, place: &Thing) -> Result<bool, Stop> {
    Ok(match place {
        Thing::Undefined => return Err(Stop::Thrown),
        Thing::List(items) => items.contains(wanted),
        Thing::Text(text) => match wanted {
            Thing::Text(wanted) => wanted.encode_utf16().count() == 1 && text.contains(&**wanted),
            _ => false,
        },
        // a function has a length, and nothing in its places
        place if place.is_function() && matches!(wanted, Thing::Undefined) => return Err(Stop::Unported("a search in a function")),
        _ => false,
    })
}

pub fn binary<'a>(sign: &str, a: &Thing<'a>, b: &Thing<'a>) -> Result<Thing<'a>, Stop> {
    Ok(Thing::Number(match sign {
        "+" => a.number() + b.number(),
        "-" => a.number() - b.number(),
        "*" => a.number() * b.number(),
        "/" => a.number() / b.number(),
        "%" => a.number() % b.number(),
        "^" => power(a.number(), b.number()),
        "==" => return Ok(Thing::Bool(a == b)),
        "!=" => return Ok(Thing::Bool(a != b)),
        "in" => return Ok(Thing::Bool(is_in(a, b)?)),
        "[" => return part(a, b),
        "||" => {
            return Ok(match (a, b) {
                (Thing::List(a), Thing::List(b)) => Thing::List(Rc::new(a.iter().chain(b.iter()).cloned().collect())),
                _ => Thing::text(&(a.to_text()? + &b.to_text()?)),
            });
        }
        _ => return Ok(Thing::Bool(compare(sign, a, b)?)),
    }))
}
