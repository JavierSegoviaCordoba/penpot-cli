// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What a layer of a copy has different from the one of its component.

mod attributes;
mod letters;
mod looks;
mod sizes;
mod wanted;

use penpot_sync_engine::cljs::Keyword;
use penpot_sync_engine::refused::Result;
use penpot_sync_engine::value::{Shape, Value};

use crate::plain::blank;
use wanted::Wanted;

pub use attributes::{OF_A_BOX, OF_A_PLACE};

/// The layer and what it is compared with.
#[derive(Clone, Copy)]
pub struct Sides<'s> {
    pub shape: &'s Shape,
    /// The layer of its component.
    pub main: &'s Shape,
    /// The layer whose place it has: another one when it was swapped.
    pub place: &'s Shape,
    /// The sides of a swapped piece whose size the place gives.
    pub given: &'s [Keyword],
    /// A whole copy.
    pub root: bool,
    pub swapped: bool,
    pub parent: Option<&'s Shape>,
    pub main_parent: Option<&'s Shape>,
}

/// What it has, and what its component says.
#[derive(Clone, Debug)]
pub struct Odd {
    pub attribute: Keyword,
    pub has: Value,
    pub want: Value,
}

/// Nil when both are the same, once tidied.
fn compared(attribute: Keyword, has: &Value, want: &Value) -> Option<Odd> {
    let (has, want) = (blank(has), blank(want));
    (has != want).then_some(Odd { attribute, has, want })
}

pub fn against(sides: &Sides) -> Result<Vec<Odd>> {
    let wanted = Wanted::new(sides);
    let mut found = wanted.odd_tokens();
    found.extend(attributes::odd(sides, &wanted));
    found.extend(looks::odd(sides, &wanted));
    found.extend(letters::odd(sides, &wanted)?);
    found.extend(sizes::odd(sides, &wanted));
    Ok(found)
}
