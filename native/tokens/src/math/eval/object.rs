// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What every object of JavaScript has. The library finds it where it looks for its own functions, and in the parts of a thing.

use super::Stop;
use super::thing::Thing;

/// The ones that begin with a letter: they are read as a sign before something, as `sin` is.
pub const WORDS: [&str; 7] = [
    "constructor",
    "toString",
    "toLocaleString",
    "valueOf",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
];
const ACCESSORS: [&str; 4] = ["__defineGetter__", "__defineSetter__", "__lookupGetter__", "__lookupSetter__"];

/// The functions and values of lists, texts, numbers and functions.
const OF_A_LIST: &str = "at concat copyWithin fill find findIndex findLast findLastIndex lastIndexOf pop push reverse shift unshift slice \
    sort splice includes indexOf join keys entries values forEach filter flat flatMap map every some reduce reduceRight toReversed \
    toSorted toSpliced with";
const OF_ANOTHER: &str = "at concat includes indexOf lastIndexOf slice anchor big blink bold charAt charCodeAt codePointAt endsWith \
    fontcolor fontsize fixed isWellFormed italics link localeCompare match matchAll normalize padEnd padStart repeat replace replaceAll \
    search small split strike sub substr substring sup startsWith toWellFormed trim trimStart trimLeft trimEnd trimRight \
    toLocaleLowerCase toLocaleUpperCase toLowerCase toUpperCase toExponential toFixed toPrecision name arguments caller apply bind call";

pub fn has(name: &str) -> bool {
    WORDS.contains(&name) || ACCESSORS.contains(&name)
}

/// The names that the library never lets through: `/^__proto__|prototype|constructor$/`.
pub fn is_forbidden(name: &str) -> bool {
    name.starts_with("__proto__") || name.contains("prototype") || name.ends_with("constructor")
}

/// One of them before a thing, which is called without an object of its own.
pub fn before<'a>(name: &str, thing: &Thing<'a>) -> Result<Thing<'a>, Stop> {
    match name {
        "toString" => Ok(Thing::text("[object Undefined]")),
        "isPrototypeOf" if matches!(thing, Thing::Undefined | Thing::Number(_) | Thing::Bool(_) | Thing::Text(_)) => Ok(Thing::Bool(false)),
        "constructor" => Err(Stop::Unported("an object of JavaScript")),
        _ => Err(Stop::Thrown),
    }
}

/// `thing.name`
pub fn member<'a>(thing: &Thing<'a>, name: &str) -> Result<Thing<'a>, Stop> {
    let is_one_of = |names: &str| has(name) || names.split_whitespace().any(|known| known == name);
    match thing {
        _ if is_forbidden(name) => Err(Stop::Thrown),
        Thing::Undefined => Err(Stop::Thrown),
        Thing::List(_) if is_one_of(OF_A_LIST) => Err(Stop::Thrown),
        Thing::Later(_) if name == "type" => Ok(Thing::text("IEXPREVAL")),
        Thing::Later(_) if name == "value" || has(name) => Err(Stop::Thrown),
        Thing::List(_) | Thing::Later(_) => Ok(Thing::Undefined),
        _ if is_one_of(OF_ANOTHER) => Err(Stop::Unported("a function of JavaScript")),
        _ => Ok(Thing::Undefined),
    }
}
