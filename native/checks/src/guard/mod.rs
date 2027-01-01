// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What a write may never do without being asked: lose a text, a token, a layer, a swapped piece or its order; leave a layer without size or
//! outside its board. Looks at the file as it was and as it would be, before anything is sent.

mod allowed;

mod order;
mod pair;
mod problem;
mod refusal;
mod rules;
mod sizes_before;

use std::sync::Arc;

use penpot_sync_engine::value::Shape;
use rustc_hash::FxHashMap;

pub use allowed::{Allow, Asked, Kind};
pub use order::in_order;
pub use problem::Problem;
pub use refusal::{Refusal, refusal};
pub use sizes_before::{Reading, Size, SizesBefore};

use crate::design::{Design, Page};
use pair::{Both, Pair};

/// What is looked at.
pub struct Write<'a> {
    /// The file as it was, with the libraries of now.
    pub before: &'a Design<'a>,
    pub after: &'a Design<'a>,
    /// What this command changes on purpose.
    pub asked: &'a Asked,
    /// To know what changed in a library.
    pub sizes_before: &'a SizesBefore,
}

/// A copy may also take what its component has: that is not a loss.
pub fn problems(write: &Write) -> Vec<Problem> {
    let old: FxHashMap<_, _> = write.before.pages().into_iter().map(|page| (page.id, page)).collect();
    let pages = write.after.pages();
    // A new page has nothing to lose.
    let pages = pages.iter().filter_map(|page| Some((page, old.get(&page.id)?)));
    pages.flat_map(|(new, old)| of_page(write, new, old)).collect()
}

fn of_page(write: &Write, new: &Page, old: &Page) -> Vec<Problem> {
    let was = write.after.with_page(new.id, old.objects);
    let both = Both {
        write,
        was: &was,
        page: &new.name,
        old: old.objects,
        new: new.objects,
    };
    let mut found = rules::of_the_tree(&both);
    for (id, now) in in_order(new.objects) {
        if let Some(was) = old.objects.get(id)
            && !same(was, now)
        {
            let pair = Pair { both: &both, id, was, now };
            found.extend(rules::OF_A_LAYER.iter().filter_map(|rule| rule(&pair)));
        }
    }
    found
}

/// Nothing touched it: it is the same thing in memory.
fn same(was: &Arc<Shape>, now: &Arc<Shape>) -> bool {
    Arc::ptr_eq(was, now)
}
