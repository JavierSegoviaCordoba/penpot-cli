// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Puts the layers inside of a copy side by side with the ones of its main, and says what to do with each: `compare-children`.

use std::sync::Arc;

use super::find::{Found, matches};
use crate::component::is_main_of;
use crate::model::{Files, Objects};
use crate::value::Shape;

/// What there is to do, in order.
#[derive(Clone, Copy)]
pub enum Step<'a> {
    OnlyInCopy(&'a Arc<Shape>),
    OnlyInMain(&'a Arc<Shape>),
    Both { copy: &'a Arc<Shape>, main: &'a Arc<Shape> },
    Swapped { copy: &'a Arc<Shape>, main: &'a Arc<Shape> },
    Moved { copy: &'a Arc<Shape>, main: &'a Arc<Shape> },
}

pub fn compare<'a>(files: &Files, copies: &Objects, mains: &Objects, in_copy: &[&'a Arc<Shape>], in_main: &[&'a Arc<Shape>]) -> Vec<Step<'a>> {
    let goes_with = |main: &Arc<Shape>, copy: &Arc<Shape>| {
        let found = |shape, objects| Found { shape, objects };
        matches(files, found(main, mains), found(copy, copies))
    };
    let pair = |main: &'a Arc<Shape>, copy: &'a Arc<Shape>| match is_main_of(main, copy) {
        true => Step::Both { copy, main },
        false => Step::Swapped { copy, main },
    };
    let (mut in_copy, mut in_main) = (in_copy.to_vec(), in_main);
    let mut steps = Vec::new();
    let mut first = 0;
    loop {
        let (copy, main) = match (in_copy.get(first), in_main.first()) {
            (None, _) => {
                steps.extend(in_main.iter().copied().map(Step::OnlyInMain));
                return steps;
            }
            (_, None) => {
                steps.extend(in_copy[first..].iter().copied().map(Step::OnlyInCopy));
                return steps;
            }
            (Some(copy), Some(main)) => (*copy, *main),
        };
        if goes_with(main, copy) {
            steps.push(pair(main, copy));
            first += 1;
            in_main = &in_main[1..];
            continue;
        }
        let Some(other) = in_copy[first..].iter().copied().find(|copy| goes_with(main, copy)) else {
            steps.push(Step::OnlyInMain(main));
            in_main = &in_main[1..];
            continue;
        };
        if !in_main.iter().any(|main| goes_with(main, copy)) {
            steps.push(Step::OnlyInCopy(copy));
            first += 1;
            continue;
        }
        steps.push(pair(main, other));
        steps.push(Step::Moved { copy: other, main });
        in_copy = in_copy[first..].iter().copied().filter(|copy| copy.id() != other.id()).collect();
        first = 0;
        in_main = &in_main[1..];
    }
}
